//! Learned domain model: scoped, proof-gated theories with typed concepts,
//! canonical laws, and source-digest provenance.
//!
//! The domain artifact is separate from the shape model (`shape-model.rheom`)
//! and shares the model store, cache, receipts, and replay discipline. It never
//! stores source paragraphs or definitions: concepts are short identifiers,
//! laws are canonical formulas/rules over the one `.rhl` evaluator, and a
//! definition answer is synthesized from those records. Candidates fill typed
//! expectations from existing shape/domain knowledge to promote; otherwise they
//! stay quarantined with a named cause.

use crate::learn::{self, TrainInput, canonical_json, short_digest};
use rheo_reason::domain_pack::{DomainPack, Fact, PackParts, Relation, RuleDecl, Term as PackTerm};
use serde::{Deserialize, Serialize};
use std::fs;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const DOMAIN_FILE: &str = "domain-model.rheom";
pub const DOMAIN_MANIFEST_FILE: &str = "domain-model.manifest.json";
pub const DOMAIN_MANIFEST_VERSION: u32 = 1;
pub const DOMAIN_SEMANTICS: &str = "rheo-domain-model/v1";
pub const DOMAIN_EXTRACTOR: &str = "domain-extractor/v16";
pub const DOMAIN_TIER_INFERRED: &str = "Inferred";
pub const DOMAIN_TIER_DECLARED: &str = "Declared";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DomainProvenance {
    pub source: String,
    pub source_hash: String,
    pub kind: String,
    pub locator: String,
    #[serde(default)]
    pub license: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Concept {
    pub name: String,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Signature {
    pub name: String,
    pub inputs: Vec<String>,
    pub output: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DomainLaw {
    pub name: String,
    pub formula: String,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DomainRelation {
    pub kind: String,
    pub from: String,
    pub to: String,
}

/// A canonical ground atom learned from prose or an authored pack.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DomainFact {
    pub pred: String,
    pub args: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DomainScope {
    Shared,
    Scoped { label: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicensedQuote {
    pub term: String,
    pub text: String,
    pub license: String,
    pub source_hash: String,
}

/// One text-free structured unit with its source digest and line locator.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StructuredUnit {
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub section: String,
    pub locator: String,
    pub source_hash: String,
}

/// Automated admission receipt for a structured library domain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdmissionEvidence {
    pub schema: String,
    pub source: String,
    pub source_hash: String,
    pub normative_blocks: usize,
    pub sections: usize,
    pub relations: usize,
    pub rules: usize,
    pub signatures: usize,
    pub recipes: usize,
    pub units_total: usize,
    pub replay_checked: usize,
    pub replay_matched: usize,
    pub held_out_blocks: usize,
    pub held_out_matched: usize,
    pub precision_bps: u32,
    pub consistency_ok: bool,
    pub admitted: bool,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub units: Vec<StructuredUnit>,
}

impl AdmissionEvidence {
    pub fn seal(&mut self) {
        self.units.sort();
        self.units.dedup();
    }

    pub fn compute_id(&self) -> String {
        format!(
            "evidence_{}",
            short_digest(&canonical_json(&json!({
                "schema": self.schema,
                "source": self.source,
                "source_hash": self.source_hash,
                "normative_blocks": self.normative_blocks,
                "sections": self.sections,
                "relations": self.relations,
                "rules": self.rules,
                "signatures": self.signatures,
                "recipes": self.recipes,
                "units_total": self.units_total,
                "replay_checked": self.replay_checked,
                "replay_matched": self.replay_matched,
                "held_out_blocks": self.held_out_blocks,
                "held_out_matched": self.held_out_matched,
                "precision_bps": self.precision_bps,
                "consistency_ok": self.consistency_ok,
                "admitted": self.admitted,
                "cause": self.cause,
                "units": self.units,
            })))
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainRecord {
    pub id: String,
    pub name: String,
    pub display: String,
    pub kind: String,
    #[serde(default)]
    pub concepts: Vec<Concept>,
    #[serde(default)]
    pub signatures: Vec<Signature>,
    #[serde(default)]
    pub laws: Vec<DomainLaw>,
    #[serde(default)]
    pub relations: Vec<DomainRelation>,
    #[serde(default)]
    pub facts: Vec<DomainFact>,
    pub pack_name: String,
    pub pack_text: String,
    pub pack_hash: u64,
    pub tier: String,
    pub scope: DomainScope,
    #[serde(default)]
    pub provenance: Vec<DomainProvenance>,
    #[serde(default)]
    pub licensed_quotes: Vec<LicensedQuote>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admission: Option<String>,
    pub expectation_id: String,
    pub receipt_id: String,
}

impl DomainRecord {
    pub fn compute_id(&self) -> String {
        let payload = json!({
            "name": self.name,
            "kind": self.kind,
            "concepts": self.concepts,
            "signatures": self.signatures,
            "laws": self.laws,
            "relations": self.relations,
            "facts": self.facts,
            "pack_name": self.pack_name,
            "pack_hash": self.pack_hash,
            "tier": self.tier,
            "scope": self.scope,
            "licensed_quotes": self.licensed_quotes,
            "admission": self.admission,
        });
        format!("domain_{}", short_digest(&canonical_json(&payload)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainCandidate {
    pub id: String,
    pub name: String,
    pub display: String,
    pub kind: String,
    #[serde(default)]
    pub concepts: Vec<Concept>,
    #[serde(default)]
    pub signatures: Vec<Signature>,
    #[serde(default)]
    pub laws: Vec<DomainLaw>,
    #[serde(default)]
    pub relations: Vec<DomainRelation>,
    #[serde(default)]
    pub facts: Vec<DomainFact>,
    #[serde(default)]
    pub pack_name: Option<String>,
    #[serde(default)]
    pub pack_text: Option<String>,
    #[serde(default)]
    pub pack_hash: Option<u64>,
    pub tier: String,
    pub scope: DomainScope,
    pub status: String,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub expectation_id: Option<String>,
    #[serde(default)]
    pub licensed_quotes: Vec<LicensedQuote>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admission: Option<String>,
    #[serde(default)]
    pub provenance: Vec<DomainProvenance>,
}

impl DomainCandidate {
    pub fn compute_id(&self) -> String {
        let payload = json!({
            "name": self.name,
            "kind": self.kind,
            "concepts": self.concepts,
            "signatures": self.signatures,
            "laws": self.laws,
            "relations": self.relations,
            "facts": self.facts,
            "scope": self.scope,
            "licensed_quotes": self.licensed_quotes,
            "admission": self.admission,
        });
        format!("candidate_{}", short_digest(&canonical_json(&payload)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypedExpectation {
    pub id: String,
    pub origin: String,
    #[serde(default)]
    pub origin_model_id: Option<String>,
    pub kind: String,
    pub host_kind: String,
    pub role: String,
    pub expected_kind: String,
    #[serde(default)]
    pub satisfied_by: Option<String>,
    pub provenance: DomainProvenance,
}

impl TypedExpectation {
    pub fn compute_id(&self) -> String {
        let payload = json!({
            "kind": self.kind,
            "host_kind": self.host_kind,
            "role": self.role,
            "expected_kind": self.expected_kind,
        });
        format!("expectation_{}", short_digest(&canonical_json(&payload)))
    }

    pub fn seal(mut self) -> Self {
        self.id = self.compute_id();
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPlan {
    pub plan_id: String,
    pub model_id: String,
    pub candidate_id: String,
    pub domain_id: String,
    pub expectation_id: String,
    pub expectation_kind: String,
    pub expectation_role: String,
    pub witness: String,
    pub source_hash: String,
    pub outcome: String,
}

impl ModelPlan {
    pub fn compute_id(&self) -> String {
        let payload = json!({
            "candidate_id": self.candidate_id,
            "domain_id": self.domain_id,
            "expectation_id": self.expectation_id,
            "expectation_kind": self.expectation_kind,
            "expectation_role": self.expectation_role,
            "witness": self.witness,
            "source_hash": self.source_hash,
            "outcome": self.outcome,
        });
        format!("plan_{}", short_digest(&canonical_json(&payload)))
    }
}

/// A durable retraction of a promoted domain; the record stays for replay,
/// but answers and discovery ignore it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Retraction {
    pub domain_id: String,
    pub reason: String,
    pub receipt_id: String,
}

/// A cross-artifact link from a promoted domain to the shape it fills.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CrossLink {
    pub kind: String,
    pub domain_id: String,
    pub expectation_id: String,
    pub shape_id: String,
    #[serde(default)]
    pub shape_model_id: String,
    pub witness: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DomainModel {
    pub semantics: String,
    pub model_id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub domains: Vec<DomainRecord>,
    #[serde(default)]
    pub candidates: Vec<DomainCandidate>,
    #[serde(default)]
    pub expectations: Vec<TypedExpectation>,
    #[serde(default)]
    pub plans: Vec<ModelPlan>,
    #[serde(default)]
    pub licensed_quotes: Vec<LicensedQuote>,
    #[serde(default)]
    pub links: Vec<CrossLink>,
    #[serde(default)]
    pub retracted: Vec<Retraction>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub evidence: BTreeMap<String, AdmissionEvidence>,
}

impl DomainModel {
    pub fn empty() -> Self {
        let mut model = Self {
            semantics: DOMAIN_SEMANTICS.to_string(),
            model_id: String::new(),
            parent_id: None,
            domains: Vec::new(),
            candidates: Vec::new(),
            expectations: Vec::new(),
            plans: Vec::new(),
            licensed_quotes: Vec::new(),
            links: Vec::new(),
            retracted: Vec::new(),
            evidence: BTreeMap::new(),
        };
        model.model_id = model.compute_id();
        model
    }

    pub fn compute_id(&self) -> String {
        let plans: Vec<Value> = self
            .plans
            .iter()
            .map(|plan| {
                json!({
                    "plan_id": plan.plan_id,
                    "candidate_id": plan.candidate_id,
                    "domain_id": plan.domain_id,
                    "expectation_id": plan.expectation_id,
                    "expectation_kind": plan.expectation_kind,
                    "expectation_role": plan.expectation_role,
                    "witness": plan.witness,
                    "source_hash": plan.source_hash,
                    "outcome": plan.outcome,
                })
            })
            .collect();
        let payload = json!({
            "semantics": self.semantics,
            "domains": self.domains,
            "candidates": self.candidates,
            "expectations": self.expectations,
            "plans": plans,
            "licensed_quotes": self.licensed_quotes,
            "links": self.links,
            "retracted": self.retracted,
            "evidence": self.evidence,
        });
        format!("domain_model_{}", short_digest(&canonical_json(&payload)))
    }

    pub fn normalize(&mut self) {
        for domain in &mut self.domains {
            domain.concepts.sort();
            domain.concepts.dedup();
            domain.signatures.sort();
            domain.signatures.dedup();
            domain.laws.sort();
            domain.laws.dedup();
            domain.relations.sort();
            domain.relations.dedup();
            domain.facts.sort();
            domain.facts.dedup();
            domain.provenance.sort();
            domain.provenance.dedup();
            domain.id = domain.compute_id();
        }
        for candidate in &mut self.candidates {
            candidate.concepts.sort();
            candidate.concepts.dedup();
            candidate.signatures.sort();
            candidate.signatures.dedup();
            candidate.laws.sort();
            candidate.laws.dedup();
            candidate.relations.sort();
            candidate.relations.dedup();
            candidate.facts.sort();
            candidate.facts.dedup();
            candidate.provenance.sort();
            candidate.provenance.dedup();
            candidate.id = candidate.compute_id();
        }
        for expectation in &mut self.expectations {
            expectation.id = expectation.compute_id();
        }
        for plan in &mut self.plans {
            plan.plan_id = plan.compute_id();
        }
        self.domains.sort_by(|left, right| left.id.cmp(&right.id));
        self.candidates
            .sort_by(|left, right| left.id.cmp(&right.id));
        self.expectations
            .sort_by(|left, right| left.id.cmp(&right.id));
        self.plans
            .sort_by(|left, right| left.plan_id.cmp(&right.plan_id));
        self.licensed_quotes.sort_by(|left, right| {
            (&left.source_hash, &left.term, &left.text).cmp(&(
                &right.source_hash,
                &right.term,
                &right.text,
            ))
        });
        self.licensed_quotes.dedup();
        self.links.sort();
        self.links.dedup();
        self.retracted.sort();
        self.retracted.dedup();
    }

    pub fn verify(&self) -> Result<(), String> {
        if self.semantics != DOMAIN_SEMANTICS {
            return Err(format!(
                "domain model: unsupported semantics `{}` (expected `{DOMAIN_SEMANTICS}`)",
                self.semantics
            ));
        }
        let expected = self.compute_id();
        if self.model_id != expected {
            return Err(format!(
                "domain model: model_id `{}` does not match payload `{expected}`",
                self.model_id
            ));
        }
        if self.parent_id.as_deref() == Some(self.model_id.as_str()) {
            return Err("domain model: parent_id equals model_id".to_string());
        }
        let mut domain_ids = BTreeSet::new();
        for domain in &self.domains {
            if !domain_ids.insert(domain.id.as_str()) {
                return Err(format!("domain model: duplicate domain `{}`", domain.id));
            }
            if domain.id != domain.compute_id() {
                return Err(format!(
                    "domain model: domain `{}` hash mismatch",
                    domain.id
                ));
            }
            if domain.tier != DOMAIN_TIER_INFERRED && domain.tier != DOMAIN_TIER_DECLARED {
                return Err(format!(
                    "domain model: domain `{}` has unknown tier `{}`",
                    domain.id, domain.tier
                ));
            }
            if domain.tier == DOMAIN_TIER_DECLARED && matches!(domain.scope, DomainScope::Shared) {
                return Err(format!(
                    "domain model: Declared domain `{}` must be scoped",
                    domain.id
                ));
            }
            if domain.provenance.is_empty() {
                return Err(format!(
                    "domain model: domain `{}` has no provenance witness",
                    domain.id
                ));
            }
            if generic_domain_kind(&domain.kind) {
                return Err(format!(
                    "domain model: domain `{}` has an untyped head kind `{}`",
                    domain.id, domain.kind
                ));
            }
            if domain.laws.is_empty()
                || !domain.laws.iter().any(|law| {
                    law_is_anchored(&domain.name, &domain.kind, &domain.concepts, law)
                })
            {
                return Err(format!(
                    "domain model: domain `{}` has no anchored law",
                    domain.id
                ));
            }
            let pack = DomainPack::parse(&domain.pack_text)
                .map_err(|reason| format!("domain model: domain `{}` pack: {reason}", domain.id))?;
            if !pack.check() || pack.hash != domain.pack_hash {
                return Err(format!(
                    "domain model: domain `{}` pack hash mismatch",
                    domain.id
                ));
            }
            if domain.laws.is_empty() || domain.concepts.is_empty() {
                return Err(format!(
                    "domain model: domain `{}` lacks a known theory",
                    domain.id
                ));
            }
            if let Some(evidence_id) = &domain.admission {
                let evidence = self.evidence.get(evidence_id).ok_or_else(|| {
                    format!(
                        "domain model: domain `{}` names missing evidence `{evidence_id}`",
                        domain.id
                    )
                })?;
                crate::domain_induct::verify_admission(evidence).map_err(|reason| {
                    format!("domain model: domain `{}` admission: {reason}", domain.id)
                })?;
            }
            if !domain.licensed_quotes.is_empty()
                && domain
                    .licensed_quotes
                    .iter()
                    .any(|quote| quote.license.trim().is_empty())
            {
                return Err(format!(
                    "domain model: domain `{}` has an unlicensed quote",
                    domain.id
                ));
            }
        }
        for (evidence_id, evidence) in &self.evidence {
            if evidence_id != &evidence.compute_id() {
                return Err(format!(
                    "domain model: evidence `{evidence_id}` hash mismatch"
                ));
            }
            if evidence.admitted {
                crate::domain_induct::verify_admission(evidence).map_err(|reason| {
                    format!("domain model: evidence `{evidence_id}`: {reason}")
                })?;
            } else if evidence.schema.trim().is_empty()
                || evidence.source_hash.trim().is_empty()
                || evidence.source.trim().is_empty()
            {
                return Err(format!(
                    "domain model: evidence `{evidence_id}` is malformed"
                ));
            }
        }
        let mut candidate_ids = BTreeSet::new();
        for candidate in &self.candidates {
            if !candidate_ids.insert(candidate.id.as_str()) {
                return Err(format!(
                    "domain model: duplicate candidate `{}`",
                    candidate.id
                ));
            }
            if candidate.id != candidate.compute_id() {
                return Err(format!(
                    "domain model: candidate `{}` hash mismatch",
                    candidate.id
                ));
            }
            if !matches!(
                candidate.status.as_str(),
                "quarantined" | "promoted" | "refused"
            ) {
                return Err(format!(
                    "domain model: candidate `{}` has unknown status `{}`",
                    candidate.id, candidate.status
                ));
            }
            if !candidate.licensed_quotes.is_empty()
                && candidate
                    .licensed_quotes
                    .iter()
                    .any(|quote| quote.license.trim().is_empty())
            {
                return Err(format!(
                    "domain model: candidate `{}` has an unlicensed quote",
                    candidate.id
                ));
            }
            if let (Some(text), Some(hash)) = (&candidate.pack_text, candidate.pack_hash) {
                let pack = DomainPack::parse(text).map_err(|reason| {
                    format!("domain model: candidate `{}` pack: {reason}", candidate.id)
                })?;
                if !pack.check() || pack.hash != hash {
                    return Err(format!(
                        "domain model: candidate `{}` pack hash mismatch",
                        candidate.id
                    ));
                }
            }
            if let Some(evidence_id) = &candidate.admission {
                let admission = self.evidence.get(evidence_id).ok_or_else(|| {
                    format!(
                        "domain model: candidate `{}` names missing evidence `{evidence_id}`",
                        candidate.id
                    )
                })?;
                if candidate.status == "promoted" {
                    crate::domain_induct::verify_admission(admission).map_err(|reason| {
                        format!("domain model: candidate `{}` admission: {reason}", candidate.id)
                    })?;
                } else if admission.schema.trim().is_empty()
                    || admission.source_hash.trim().is_empty()
                    || (admission.admitted && admission.units.is_empty())
                {
                    return Err(format!(
                        "domain model: candidate `{}` evidence is malformed",
                        candidate.id
                    ));
                }
            }
            if candidate.status != "promoted"
                && candidate.cause.as_deref().is_none_or(str::is_empty)
            {
                return Err(format!(
                    "domain model: {} candidate `{}` has no named cause",
                    candidate.status, candidate.id
                ));
            }
        }
        let mut expectation_ids = BTreeSet::new();
        for expectation in &self.expectations {
            if !expectation_ids.insert(expectation.id.as_str()) {
                return Err(format!(
                    "domain model: duplicate expectation `{}`",
                    expectation.id
                ));
            }
            if expectation.id != expectation.compute_id() {
                return Err(format!(
                    "domain model: expectation `{}` hash mismatch",
                    expectation.id
                ));
            }
        }
        let mut plan_ids = BTreeSet::new();
        for plan in &self.plans {
            if !plan_ids.insert(plan.plan_id.as_str()) {
                return Err(format!("domain model: duplicate plan `{}`", plan.plan_id));
            }
            if plan.plan_id != plan.compute_id() {
                return Err(format!(
                    "domain model: plan `{}` hash mismatch",
                    plan.plan_id
                ));
            }
            if plan.model_id != self.model_id {
                return Err(format!(
                    "domain model: plan `{}` model_id does not match model",
                    plan.plan_id
                ));
            }
            if !domain_ids.contains(plan.domain_id.as_str()) {
                return Err(format!(
                    "domain model: plan `{}` names missing domain",
                    plan.plan_id
                ));
            }
            if !expectation_ids.contains(plan.expectation_id.as_str()) {
                return Err(format!(
                    "domain model: plan `{}` names missing expectation",
                    plan.plan_id
                ));
            }
            if !candidate_ids.contains(plan.candidate_id.as_str()) {
                return Err(format!(
                    "domain model: plan `{}` names missing candidate",
                    plan.plan_id
                ));
            }
        }
        for link in &self.links {
            if !domain_ids.contains(link.domain_id.as_str())
                || !expectation_ids.contains(link.expectation_id.as_str())
                || link.shape_id.trim().is_empty()
                || link.witness.trim().is_empty()
            {
                return Err(format!(
                    "domain model: cross-link for `{}` has an invalid endpoint",
                    link.domain_id
                ));
            }
        }
        for expectation in &self.expectations {
            if expectation.origin.starts_with("shape:")
                && expectation
                    .origin
                    .strip_prefix("shape:")
                    .is_none_or(str::is_empty)
            {
                return Err(format!(
                    "domain model: expectation `{}` has an empty shape origin",
                    expectation.id
                ));
            }
        }
        let mut retracted_ids = BTreeSet::new();
        for retraction in &self.retracted {
            if !domain_ids.contains(retraction.domain_id.as_str())
                || retraction.reason.trim().is_empty()
                || retraction.receipt_id.trim().is_empty()
            {
                return Err(format!(
                    "domain model: retraction for `{}` has an invalid endpoint",
                    retraction.domain_id
                ));
            }
            if !retracted_ids.insert(retraction.domain_id.as_str()) {
                return Err(format!(
                    "domain model: duplicate retraction for `{}`",
                    retraction.domain_id
                ));
            }
        }
        for quote in &self.licensed_quotes {
            if quote.license.trim().is_empty() {
                return Err("domain model: a licensed quote has no license".to_string());
            }
        }
        Ok(())
    }

    /// Verify cross-artifact links and shape-derived expectations against the
    /// current shape model. Shape IDs are content-addressed and append-only,
    /// so a missing ID is a real dangling/stale origin, not a version change.
    pub fn verify_links(&self, shape_model: Option<&crate::model::ShapeModel>) -> Result<(), String> {
        let needs_shape = !self.links.is_empty()
            || self
                .expectations
                .iter()
                .any(|expectation| expectation.origin.starts_with("shape:"));
        if needs_shape && shape_model.is_none() {
            return Err(
                "domain model: shape-derived expectations/links require a shape model to verify"
                    .to_string(),
            );
        }
        let Some(shape_model) = shape_model else {
            return Ok(());
        };
        let shape_ids: BTreeSet<&str> = shape_model
            .shapes
            .iter()
            .map(|shape| shape.id.as_str())
            .collect();
        for expectation in &self.expectations {
            if let Some(shape_id) = expectation.origin.strip_prefix("shape:")
                && !shape_ids.contains(shape_id)
            {
                return Err(format!(
                    "domain model: expectation `{}` names missing shape `{shape_id}`",
                    expectation.id
                ));
            }
            if let Some(origin_model) = &expectation.origin_model_id
                && origin_model.trim().is_empty()
            {
                return Err(format!(
                    "domain model: expectation `{}` has an empty origin model id",
                    expectation.id
                ));
            }
        }
        for link in &self.links {
            if !shape_ids.contains(link.shape_id.as_str()) {
                return Err(format!(
                    "domain model: cross-link names missing shape `{}`",
                    link.shape_id
                ));
            }
            if let Some(expectation) = self
                .expectations
                .iter()
                .find(|expectation| expectation.id == link.expectation_id)
                && let Some(origin_model) = &expectation.origin_model_id
                && !link.shape_model_id.is_empty()
                && origin_model != &link.shape_model_id
            {
                return Err(format!(
                    "domain model: cross-link `{}` disagrees with expectation origin model",
                    link.expectation_id
                ));
            }
        }
        Ok(())
    }

    pub fn is_retracted(&self, domain_id: &str) -> bool {
        self.retracted
            .iter()
            .any(|retraction| retraction.domain_id == domain_id)
    }

    pub fn retract(&mut self, domain_id: &str, reason: &str) -> Result<String, String> {
        if !self.domains.iter().any(|domain| domain.id == domain_id) {
            return Err(format!("domain model: domain `{domain_id}` not found"));
        }
        if self.is_retracted(domain_id) {
            return Err(format!("domain model: domain `{domain_id}` is already retracted"));
        }
        let reason = reason.trim();
        let reason = if reason.is_empty() {
            "manual_retraction"
        } else {
            reason
        };
        let receipt_id = format!(
            "retract_{}",
            short_digest(&canonical_json(&json!({
                "domain_id": domain_id,
                "reason": reason,
            })))
        );
        self.retracted.push(Retraction {
            domain_id: domain_id.to_string(),
            reason: reason.to_string(),
            receipt_id: receipt_id.clone(),
        });
        Ok(receipt_id)
    }

    pub fn answer_question(&self, question: &str) -> DomainAnswer {
        answer_question(self, question)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DomainAnswer {
    Answered {
        json: Value,
        text: String,
    },
    Refused {
        code: String,
        reason: String,
        term: Option<String>,
        model_id: String,
    },
    Unmatched,
}

fn domain_dir() -> Result<PathBuf, String> {
    learn::resolve_model_dir(None)
}

pub fn domain_paths(dir: &Path) -> (PathBuf, PathBuf) {
    (dir.join(DOMAIN_FILE), dir.join(DOMAIN_MANIFEST_FILE))
}

pub fn load_domain_model(dir: &Path) -> Result<Option<DomainModel>, String> {
    let (path, _) = domain_paths(dir);
    let Some(model) = learn::load_json::<DomainModel>(&path)? else {
        return Ok(None);
    };
    model.verify()?;
    Ok(Some(model))
}

pub fn load_domain_manifest(dir: &Path) -> Result<Option<DomainManifest>, String> {
    let (_, path) = domain_paths(dir);
    let Some(manifest) = learn::load_json::<DomainManifest>(&path)? else {
        return Ok(None);
    };
    manifest.verify()?;
    Ok(Some(manifest))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainTrainedSource {
    pub path: String,
    pub hash: String,
    pub kind: String,
    pub extractor: String,
    pub candidates: usize,
    pub promoted: usize,
    pub quarantined: usize,
    #[serde(default)]
    pub refused: usize,
    #[serde(default)]
    pub refused_causes: BTreeMap<String, usize>,
    #[serde(default)]
    pub auto_admitted: usize,
    #[serde(default)]
    pub auto_quarantined: usize,
    #[serde(default)]
    pub auto_retracted: usize,
    #[serde(default)]
    pub held_out_checked: usize,
    #[serde(default)]
    pub held_out_matched: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DomainReceipt {
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub model_id: String,
    #[serde(default)]
    pub promoted: Vec<String>,
    #[serde(default)]
    pub quarantined: Vec<String>,
    #[serde(default)]
    pub refused_causes: BTreeMap<String, usize>,
    #[serde(default)]
    pub witness_digests: Vec<String>,
    #[serde(default)]
    pub plans: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainManifest {
    pub version: u32,
    pub extractor: String,
    pub model_id: String,
    #[serde(default)]
    pub sources: BTreeMap<String, DomainTrainedSource>,
    #[serde(default)]
    pub last_receipt: Option<DomainReceipt>,
}

impl Default for DomainManifest {
    fn default() -> Self {
        Self {
            version: DOMAIN_MANIFEST_VERSION,
            extractor: DOMAIN_EXTRACTOR.to_string(),
            model_id: String::new(),
            sources: BTreeMap::new(),
            last_receipt: None,
        }
    }
}

impl DomainManifest {
    pub fn verify(&self) -> Result<(), String> {
        if self.version != DOMAIN_MANIFEST_VERSION {
            return Err(format!(
                "domain manifest: unsupported version {} (expected {DOMAIN_MANIFEST_VERSION})",
                self.version
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
pub struct DomainTrainReport {
    pub model_id: String,
    pub parent_id: Option<String>,
    pub analyzed: usize,
    pub skipped: usize,
    pub refused: usize,
    pub promoted: usize,
    pub quarantined: usize,
    pub expectations_added: usize,
    pub guided_sources: usize,
    pub guided_sections: usize,
    pub core_expectations: usize,
    pub blessed_packs: usize,
    pub auto_candidates: usize,
    pub auto_admitted: usize,
    pub auto_quarantined: usize,
    pub auto_retracted: usize,
    pub held_out_checked: usize,
    pub held_out_matched: usize,
    pub domains_total: usize,
    pub refused_causes: BTreeMap<String, usize>,
    pub promoted_ids: Vec<String>,
    pub quarantined_ids: Vec<String>,
    pub model_path: PathBuf,
    pub manifest_path: PathBuf,
}

impl DomainTrainReport {
    pub fn to_json(&self, target: &str) -> Value {
        json!({
            "status": "ok",
            "target": target,
            "model_id": self.model_id,
            "parent_id": self.parent_id,
            "analyzed": self.analyzed,
            "skipped": self.skipped,
            "refused": self.refused,
            "promoted": self.promoted,
            "quarantined": self.quarantined,
            "expectations_added": self.expectations_added,
            "guided_sources": self.guided_sources,
            "guided_sections": self.guided_sections,
            "core_expectations": self.core_expectations,
            "blessed_packs": self.blessed_packs,
            "auto_candidates": self.auto_candidates,
            "auto_admitted": self.auto_admitted,
            "auto_quarantined": self.auto_quarantined,
            "auto_retracted": self.auto_retracted,
            "held_out_checked": self.held_out_checked,
            "held_out_matched": self.held_out_matched,
            "domains_total": self.domains_total,
            "promoted_ids": self.promoted_ids,
            "quarantined_ids": self.quarantined_ids,
            "refused_causes": self.refused_causes,
            "model": self.model_path.display().to_string(),
            "manifest": self.manifest_path.display().to_string(),
        })
    }
}

pub fn save_domain_model(
    dir: &Path,
    model: &DomainModel,
    manifest: &DomainManifest,
) -> Result<(), String> {
    model.verify()?;
    manifest.verify()?;
    let model_body = learn::json_body(model)?;
    let manifest_body = learn::json_body(manifest)?;
    learn::atomic_save_pair(
        dir,
        DOMAIN_FILE,
        &model_body,
        DOMAIN_MANIFEST_FILE,
        &manifest_body,
    )
}

pub(crate) fn normalize_id(text: &str) -> String {
    let mut out = String::new();
    let mut last_sep = false;
    let mut previous_lower = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            if ch.is_ascii_uppercase() && previous_lower && !last_sep && !out.is_empty() {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
            last_sep = false;
            previous_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        } else if !last_sep && !out.is_empty() {
            out.push('_');
            last_sep = true;
            previous_lower = false;
        }
    }
    let mut out = out.trim_matches('_').to_string();
    if out.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        out.insert_str(0, "n_");
    }
    out
}

fn compact(text: &str) -> String {
    text.chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

fn kind_compatible(expected: &str, actual: &str) -> bool {
    let expected = compact(expected);
    let actual = compact(actual);
    !expected.is_empty()
        && !actual.is_empty()
        && (expected == actual || expected.contains(&actual) || actual.contains(&expected))
}

fn clean_phrase(text: &str) -> String {
    text.trim()
        .trim_matches(|ch: char| ch == '`' || ch == '"' || ch == '\'' || ch == '[' || ch == ']')
        .trim_end_matches(['.', ',', ';', ':'])
        .trim()
        .to_string()
}

fn strip_article(text: &str) -> String {
    let text = clean_phrase(text);
    let lower = text.to_ascii_lowercase();
    for prefix in ["a ", "an ", "the "] {
        if lower.starts_with(prefix) {
            return text[prefix.len()..].trim().to_string();
        }
    }
    text
}

fn short_kind(text: &str) -> Option<String> {
    let kind = strip_article(text);
    if kind.is_empty() || kind.split_whitespace().count() > 3 {
        return None;
    }
    if kind.contains([',', ';', ':', '?', '!', '"', '\'']) {
        return None;
    }
    let lower = kind.to_ascii_lowercase();
    if lower.contains("generated by")
        || lower.contains("defined as")
        || lower.contains(" that ")
        || lower.contains(" which ")
        || lower.contains(" because ")
    {
        return None;
    }
    Some(kind)
}

pub(crate) fn seal_candidate(candidate: &mut DomainCandidate) {
    candidate.concepts.sort();
    candidate.concepts.dedup();
    candidate.signatures.sort();
    candidate.signatures.dedup();
    candidate.laws.sort();
    candidate.laws.dedup();
    candidate.relations.sort();
    candidate.relations.dedup();
    candidate.facts.sort();
    candidate.facts.dedup();
    candidate.provenance.sort();
    candidate.provenance.dedup();
    candidate.id = candidate.compute_id();
}

fn seal_domain(domain: &mut DomainRecord) {
    domain.concepts.sort();
    domain.concepts.dedup();
    domain.signatures.sort();
    domain.signatures.dedup();
    domain.laws.sort();
    domain.laws.dedup();
    domain.relations.sort();
    domain.relations.dedup();
    domain.facts.sort();
    domain.facts.dedup();
    domain.provenance.sort();
    domain.provenance.dedup();
    domain.id = domain.compute_id();
}

const MAX_EXTRACT_CONCEPTS: usize = 256;
const MAX_EXTRACT_SIGNATURES: usize = 128;
const MAX_EXTRACT_LAWS: usize = 128;
const MAX_EXTRACT_RELATIONS: usize = 256;
const MAX_EXTRACT_FACTS: usize = 256;

fn add_concept(concepts: &mut BTreeMap<String, Concept>, concept: Concept) {
    if concepts.contains_key(&concept.name) || concepts.len() < MAX_EXTRACT_CONCEPTS {
        concepts.entry(concept.name.clone()).or_insert(concept);
    }
}

fn add_signature(signatures: &mut BTreeMap<String, Signature>, signature: Signature) {
    if signatures.contains_key(&signature.name) || signatures.len() < MAX_EXTRACT_SIGNATURES {
        signatures
            .entry(signature.name.clone())
            .or_insert(signature);
    }
}

fn add_law(laws: &mut Vec<DomainLaw>, law: DomainLaw) {
    if laws.len() < MAX_EXTRACT_LAWS && !laws.iter().any(|existing| existing == &law) {
        laws.push(law);
    }
}

fn add_relation(relations: &mut Vec<DomainRelation>, relation: DomainRelation) {
    if relations.len() < MAX_EXTRACT_RELATIONS && !relations.contains(&relation) {
        relations.push(relation);
    }
}

fn add_fact(facts: &mut Vec<DomainFact>, fact: DomainFact) {
    if facts.len() < MAX_EXTRACT_FACTS && !facts.contains(&fact) {
        facts.push(fact);
    }
}

fn plausible_subject(subject: &str) -> Option<String> {
    let cleaned = clean_phrase(subject);
    let name = normalize_id(&cleaned);
    let lower = cleaned.to_ascii_lowercase();
    if name.is_empty()
        || cleaned.split_whitespace().count() > 4
        || !cleaned
            .chars()
            .next()
            .is_some_and(|ch| ch.is_alphanumeric())
        || !cleaned
            .chars()
            .next()
            .is_some_and(|ch| ch.is_uppercase() || ch.is_ascii_digit())
        || ["the ", "a ", "an ", "this ", "that ", "these ", "those ", "in this "]
            .iter()
            .any(|prefix| lower.starts_with(prefix))
        || [" who ", " which ", " that ", " where ", " when ", " whose "]
            .iter()
            .any(|cue| lower.contains(cue))
    {
        return None;
    }
    if matches!(
        name.as_str(),
        "this"
            | "that"
            | "it"
            | "these"
            | "those"
            | "there"
            | "here"
            | "he"
            | "she"
            | "they"
            | "we"
            | "i"
            | "one"
            | "which"
            | "what"
            | "who"
            | "where"
            | "when"
    ) {
        return None;
    }
    if name.contains("require")
        || cleaned.ends_with('?')
        || cleaned.contains([',', ';', ':', '"', '\'', '(', ')'])
    {
        return None;
    }
    Some(name)
}

struct ExtractedSource {
    candidate: Option<DomainCandidate>,
    expectations: Vec<TypedExpectation>,
    refusal: Option<String>,
    evidence: Option<AdmissionEvidence>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ParsedProseAtom {
    pred: &'static str,
    args: (String, String),
    subject_display: String,
}

fn prose_term_ok(id: &str) -> bool {
    if id.len() < 2 || id.len() > 64 || id.split('_').count() > 4 {
        return false;
    }
    let first = id.split('_').next().unwrap_or("");
    let rejected = [
        "it", "its", "they", "them", "their", "he", "him", "his", "she", "her", "we",
        "us", "you", "your", "i", "this", "that", "these", "those", "there", "here",
        "one", "which", "what", "who", "where", "when", "something", "everything",
        "anything", "nothing", "although", "because", "therefore", "thus", "however",
        "usually", "everyone", "anyone", "someone", "thi", "a", "an", "the", "and",
        "or", "but", "if", "then", "than", "also", "only", "very", "just", "been",
        "being", "was", "were", "is", "are", "has", "have", "had",
    ];
    if rejected.contains(&first) || rejected.contains(&id) {
        return false;
    }
    !id.chars().all(|ch| ch.is_ascii_digit())
}

fn parse_prose_atom(text: &str) -> Option<ParsedProseAtom> {
    let cleaned = clean_phrase(text);
    let lower = cleaned.to_ascii_lowercase();
    if cleaned.is_empty()
        || cleaned.len() > 160
        || cleaned.contains([',', ';', ':', '?', '!', '"', '\''])
        || lower.starts_with("if ")
        || lower.starts_with("when ")
        || lower.starts_with("unless ")
        || lower.contains(" not ")
        || lower.starts_with("not ")
        || lower.contains(" and ")
        || lower.contains(" or ")
        || lower.contains(" but ")
    {
        return None;
    }
    let (pred, subject, object) = if let Some((subject, object)) = cleaned.split_once(" is ") {
        ("classified_as", subject, object)
    } else if let Some((subject, object)) = cleaned.split_once(" are ") {
        ("classified_as", subject, object)
    } else if let Some((subject, object)) = cleaned.split_once(" has ") {
        ("has_property", subject, object)
    } else if let Some((subject, object)) = cleaned.split_once(" have ") {
        ("has_property", subject, object)
    } else {
        return None;
    };
    if subject.contains(" that ")
        || object.contains(" that ")
        || object.contains(" is ")
        || object.contains(" are ")
        || object.contains(" has ")
        || object.contains(" have ")
    {
        return None;
    }
    let subject_id = normalize_id(&rheo_read::chain::key(subject));
    let object_id = normalize_id(&rheo_read::chain::key(object));
    if !prose_term_ok(&subject_id) || !prose_term_ok(&object_id) {
        return None;
    }
    let subject_display = strip_article(subject);
    Some(ParsedProseAtom {
        pred,
        args: (subject_id, object_id),
        subject_display,
    })
}

fn strip_condition_lead(text: &str) -> &str {
    let trimmed = text.trim();
    let lower = trimmed.to_ascii_lowercase();
    for cue in [
        "if ",
        "when ",
        "whenever ",
        "provided that ",
        "given that ",
    ] {
        if lower.starts_with(cue) {
            return trimmed[cue.len()..].trim();
        }
    }
    trimmed
}

fn register_prose_term(concepts: &mut BTreeMap<String, Concept>, id: &str) {
    add_concept(
        concepts,
        Concept {
            name: id.to_string(),
            kind: "entity".to_string(),
        },
    );
}

fn example_sentence(sentence: &str) -> bool {
    let lower = sentence.to_ascii_lowercase();
    lower.starts_with("for example")
        || lower.starts_with("for instance")
        || lower.contains(" for example")
        || lower.contains(" for instance")
        || lower.contains(" e.g.")
        || lower.starts_with("suppose ")
        || lower.starts_with("imagine ")
        || lower.starts_with("consider ")
        || lower.starts_with("let us ")
}

fn extract_prose_inferences(
    text: &str,
    key: &str,
    concepts: &mut BTreeMap<String, Concept>,
    laws: &mut Vec<DomainLaw>,
    facts: &mut Vec<DomainFact>,
    main_name: &mut Option<String>,
    display: &mut Option<String>,
) {
    for (sentence, _cite) in rheo_read::discourse::sentences(key, text) {
        if example_sentence(&sentence) {
            continue;
        }
        if let Some((condition, consequent)) = rheo_reason::spec::split_condition(&sentence) {
            let body = strip_condition_lead(condition);
            let head = consequent
                .trim()
                .strip_prefix("then ")
                .unwrap_or(consequent.trim());
            if let (Some(body), Some(head)) = (parse_prose_atom(body), parse_prose_atom(head)) {
                let formula = format!(
                    "{}({}, {}) :- {}({}, {})",
                    head.pred, head.args.0, head.args.1, body.pred, body.args.0, body.args.1
                );
                add_law(
                    laws,
                    DomainLaw {
                        name: format!("{}_rule", head.pred),
                        formula,
                        kind: "rule".to_string(),
                    },
                );
                for id in [&body.args.0, &body.args.1, &head.args.0, &head.args.1] {
                    register_prose_term(concepts, id);
                }
                if main_name.is_none() {
                    *main_name = Some(body.args.0.clone());
                    *display = Some(body.subject_display.clone());
                }
            }
            continue;
        }
        if let Some(atom) = parse_prose_atom(&sentence) {
            add_fact(
                facts,
                DomainFact {
                    pred: atom.pred.to_string(),
                    args: vec![atom.args.0.clone(), atom.args.1.clone()],
                },
            );
            register_prose_term(concepts, &atom.args.0);
            register_prose_term(concepts, &atom.args.1);
            if main_name.is_none() {
                *main_name = Some(atom.args.0.clone());
                *display = Some(atom.subject_display.clone());
            }
        }
    }
}

fn extract_source(
    text: &str,
    key: &str,
    hash: &str,
    kind: &str,
) -> Result<ExtractedSource, String> {
    extract_source_at(text, key, hash, kind, 0, true)
}

fn extract_source_without_inferences(
    text: &str,
    key: &str,
    hash: &str,
    kind: &str,
) -> Result<ExtractedSource, String> {
    extract_source_at(text, key, hash, kind, 0, false)
}

fn extract_source_at(
    text: &str,
    key: &str,
    hash: &str,
    kind: &str,
    line_offset: usize,
    parse_inferences: bool,
) -> Result<ExtractedSource, String> {
    if kind == "blessed" {
        return extract_blessed_source(text, key, hash, kind);
    }
    let normalized = learn::normalize_document(text);
    let text = normalized.as_str();
    let mut concepts: BTreeMap<String, Concept> = BTreeMap::new();
    let mut signatures: BTreeMap<String, Signature> = BTreeMap::new();
    let mut laws: Vec<DomainLaw> = Vec::new();
    let mut relations: Vec<DomainRelation> = Vec::new();
    let mut facts: Vec<DomainFact> = Vec::new();
    let mut expectations: Vec<TypedExpectation> = Vec::new();
    let mut display: Option<String> = None;
    let mut main_name: Option<String> = None;
    let mut license: Option<String> = None;
    let mut quote: Option<String> = None;
    let narrative_head: String = text.chars().take(4000).collect::<String>().to_ascii_lowercase();
    let narrative = [
        "in this movie",
        "in this film",
        "this is a fictional story",
        "fictional story",
        "once upon a time",
        "movie plot",
        "film plot",
        "a work of fiction",
    ]
    .iter()
    .any(|cue| narrative_head.contains(cue));
    for (index, raw) in text.lines().enumerate() {
        let line_no = index + 1 + line_offset;
        let line = raw.trim();
        if line.is_empty()
            || line.starts_with('#')
            || learn::ocr_noise_reason(line).is_some()
        {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        let sentence_line = line.ends_with('.');
        if let Some(rest) = lower.strip_prefix("license:").map(|_| line[8..].trim()) {
            if !rest.is_empty() {
                license = Some(rest.to_string());
            }
            continue;
        }
        if lower.starts_with("quote:")
            || lower.starts_with("definition quote:")
            || lower.starts_with("verbatim:")
        {
            if let Some((_, rest)) = line.split_once(':') {
                quote = Some(rest.trim().to_string());
            }
            continue;
        }
        let locator = format!("line:{line_no}");
        let provenance = DomainProvenance {
            source: key.to_string(),
            source_hash: hash.to_string(),
            kind: kind.to_string(),
            locator: locator.clone(),
            license: license.clone().unwrap_or_default(),
        };
        // Canonical form line: rule, named law, or symbolic equation.
        if let Some(form) = learn::line_form_kind(line) {
            match form {
                "rule" => {
                    let rest = line.split_once(':').map(|(_, rest)| rest).unwrap_or("");
                    let formula = clean_phrase(rest);
                    let head = formula.split(":-").next().unwrap_or("").trim();
                    let name = head
                        .split('(')
                        .next()
                        .map(normalize_id)
                        .filter(|value| !value.is_empty())
                        .unwrap_or_else(|| "rule".to_string());
                    add_law(
                        &mut laws,
                        DomainLaw {
                            name,
                            formula,
                            kind: "rule".to_string(),
                        },
                    );
                }
                "law" => {
                    let rest = line.split_once(':').map(|(_, rest)| rest).unwrap_or("");
                    let formula = clean_phrase(rest);
                    if formula.contains('=') {
                        record_equation(&formula, &mut laws, &mut signatures);
                    }
                }
                "equation" => {
                    let formula = clean_phrase(line);
                    record_equation(&formula, &mut laws, &mut signatures);
                }
                _ => {}
            }
            continue;
        }
        // Expectation line: `<X> requires a <role> [that is a <kind>].`
        if sentence_line
            && let Some((subject, rest)) = line
            .split_once(" requires a ")
            .or_else(|| line.split_once(" requires an "))
            .or_else(|| line.split_once(" requires "))
        {
            let (role_text, kind_text) = rest
                .split_once(" that is a ")
                .or_else(|| rest.split_once(" that is an "))
                .or_else(|| rest.split_once(" that is "))
                .map(|(role, kind)| (role, Some(kind)))
                .unwrap_or((rest, None));
            let Some(host_kind) = plausible_subject(subject) else {
                continue;
            };
            let role = normalize_id(role_text);
            let expected_kind = kind_text
                .and_then(short_kind)
                .map(|value| normalize_id(&value))
                .unwrap_or_else(|| role.clone());
            if !host_kind.is_empty()
                && !role.is_empty()
                && !expected_kind.is_empty()
                && role_text.split_whitespace().count() <= 4
                && !role_text.contains([',', ';', ':', '?', '!'])
                && expectations.len() < 32
            {
                expectations.push(
                    TypedExpectation {
                        id: String::new(),
                        origin: format!("source:{key}:{locator}"),
                        origin_model_id: None,
                        kind: "component".to_string(),
                        host_kind,
                        role,
                        expected_kind,
                        satisfied_by: None,
                        provenance: provenance.clone(),
                    }
                    .seal(),
                );
            }
            continue;
        }
        // Relations: `<X> specializes <Y>.` / `<X> uses <Y>.`
        if sentence_line
            && let Some((subject, rest)) = line.split_once(" specializes ")
        {
            let from = plausible_subject(subject);
            let to = plausible_subject(rest);
            if let (Some(from), Some(to)) = (from, to) {
                add_relation(
                    &mut relations,
                    DomainRelation {
                        kind: "specializes".to_string(),
                        from,
                        to,
                    },
                );
            }
            continue;
        }
        if sentence_line
            && let Some((subject, rest)) = line
            .split_once(" uses ")
            .filter(|(_, rest)| !rest.contains(" that is "))
        {
            let from = plausible_subject(subject);
            let to = plausible_subject(rest);
            if let (Some(from), Some(to)) = (from, to) {
                add_relation(
                    &mut relations,
                    DomainRelation {
                        kind: "uses".to_string(),
                        from,
                        to,
                    },
                );
            }
            continue;
        }
        // Definition lines, kept short and canonical. A component or
        // expectation line may contain `that is a`; those are handled above.
        if sentence_line
            && !line.contains(" has a ")
            && !line.contains(" has an ")
            && !line.contains(" has ")
            && !line.contains(" requires ")
            && let Some((subject, rest)) = line
                .split_once(" is a type of ")
                .or_else(|| line.split_once(" is an "))
                .or_else(|| line.split_once(" is a "))
        {
            if let Some(kind_text) = short_kind(rest)
                && let Some(name) = plausible_subject(subject)
            {
                let concept_kind = normalize_id(&kind_text);
                if !concept_kind.is_empty() {
                    add_concept(
                        &mut concepts,
                        Concept {
                            name: name.clone(),
                            kind: concept_kind.clone(),
                        },
                    );
                    if main_name.is_none() {
                        main_name = Some(name.clone());
                        display = Some(clean_phrase(subject));
                    }
                }
            }
            continue;
        }
        if sentence_line
            && let Some((subject, rest)) = line.split_once(" is defined as ")
        {
            if let Some(kind_text) = short_kind(rest)
                && let Some(name) = plausible_subject(subject)
            {
                let concept_kind = normalize_id(&kind_text);
                if !concept_kind.is_empty() {
                    add_concept(
                        &mut concepts,
                        Concept {
                            name: name.clone(),
                            kind: concept_kind,
                        },
                    );
                    if main_name.is_none() {
                        main_name = Some(name);
                        display = Some(clean_phrase(subject));
                    }
                }
            }
            continue;
        }
        // Component lines: `<X> has a <role> [that is a <kind>].`
        if sentence_line
            && let Some((subject, rest)) = line
            .split_once(" has a ")
            .or_else(|| line.split_once(" has an "))
            .or_else(|| line.split_once(" has "))
        {
            let Some(host) = plausible_subject(subject) else {
                continue;
            };
            let (role_text, kind_text) = rest
                .split_once(" that is a ")
                .or_else(|| rest.split_once(" that is an "))
                .or_else(|| rest.split_once(" that is "))
                .map(|(role, kind)| (role, Some(kind)))
                .unwrap_or((rest, None));
            let role = normalize_id(role_text);
            if role.is_empty()
                || role_text.split_whitespace().count() > 4
                || role_text.contains([',', ';', ':', '?', '!', '"'])
            {
                continue;
            }
            let component_kind = kind_text
                .and_then(short_kind)
                .map(|value| normalize_id(&value))
                .unwrap_or_else(|| role.clone());
            add_concept(
                &mut concepts,
                Concept {
                    name: host.clone(),
                    kind: "entity".to_string(),
                },
            );
            if main_name.is_none() {
                main_name = Some(host.clone());
                display = Some(clean_phrase(subject));
            }
            add_concept(
                &mut concepts,
                Concept {
                    name: role.clone(),
                    kind: component_kind,
                },
            );
            add_relation(
                &mut relations,
                DomainRelation {
                    kind: "has_component".to_string(),
                    from: host,
                    to: role,
                },
            );
            continue;
        }
    }
    if parse_inferences {
        extract_prose_inferences(
            text,
            key,
            &mut concepts,
            &mut laws,
            &mut facts,
            &mut main_name,
            &mut display,
        );
    }
    if quote.is_some() && license.as_deref().is_none_or(str::is_empty) {
        return Err("unlicensed_source".to_string());
    }
    if concepts.is_empty() && laws.is_empty() {
        if !expectations.is_empty() {
            return Ok(ExtractedSource {
                candidate: None,
                expectations,
                refusal: None,
                evidence: None,
            });
        }
        let cause = if narrative {
            "description_only"
        } else if text.trim().is_empty() {
            "empty_source"
        } else {
            "no_laws"
        };
        return Ok(ExtractedSource {
            candidate: None,
            expectations: Vec::new(),
            refusal: Some(cause.to_string()),
            evidence: None,
        });
    }
    let name = main_name.unwrap_or_else(|| "domain".to_string());
    let display = display.unwrap_or_else(|| name.replace('_', " "));
    let kind = concepts
        .get(&name)
        .map(|concept| concept.kind.clone())
        .unwrap_or_else(|| "domain".to_string());
    let scope = if narrative {
        DomainScope::Scoped {
            label: "fictional".to_string(),
        }
    } else {
        DomainScope::Shared
    };
    let tier = if narrative {
        DOMAIN_TIER_DECLARED.to_string()
    } else {
        DOMAIN_TIER_INFERRED.to_string()
    };
    let licensed_quotes = quote
        .zip(license)
        .map(|(text, license)| {
            vec![LicensedQuote {
                term: display.clone(),
                text,
                license,
                source_hash: hash.to_string(),
            }]
        })
        .unwrap_or_default();
    let provenance = vec![DomainProvenance {
        source: key.to_string(),
        source_hash: hash.to_string(),
        kind: kind.to_string(),
        locator: format!("line:{}", line_offset + 1),
        license: String::new(),
    }];
    let mut candidate = DomainCandidate {
        id: String::new(),
        name,
        display,
        kind,
        concepts: concepts.into_values().collect(),
        signatures: signatures.into_values().collect(),
        laws,
        relations,
        facts,
        pack_name: None,
        pack_text: None,
        pack_hash: None,
        tier,
        scope,
        status: "quarantined".to_string(),
        cause: None,
        expectation_id: None,
        licensed_quotes,
        admission: None,
        provenance,
    };
    seal_candidate(&mut candidate);
    Ok(ExtractedSource {
        candidate: Some(candidate),
        expectations,
        refusal: None,
        evidence: None,
    })
}

fn record_equation(
    formula: &str,
    laws: &mut Vec<DomainLaw>,
    signatures: &mut BTreeMap<String, Signature>,
) {
    let (left, right) = formula.split_once('=').unwrap_or((formula, ""));
    let op = first_call(left)
        .or_else(|| first_call(right))
        .unwrap_or_else(|| "law".to_string());
    let name = format!("{op}_law");
    if !laws
        .iter()
        .any(|law| law.kind == "equation" && law.formula == formula)
    {
        add_law(
            laws,
            DomainLaw {
                name,
                formula: formula.to_string(),
                kind: "equation".to_string(),
            },
        );
    }
    for side in [left, right] {
        for (op, arity) in calls(side) {
            add_signature(
                signatures,
                Signature {
                    name: op,
                    inputs: vec!["Carrier".to_string(); arity],
                    output: "Carrier".to_string(),
                },
            );
        }
    }
}

fn first_call(text: &str) -> Option<String> {
    calls(text).into_iter().next().map(|(name, _)| name)
}

fn calls(text: &str) -> Vec<(String, usize)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if !(bytes[index].is_ascii_alphabetic() || bytes[index] == b'_') {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
        {
            index += 1;
        }
        let name = &text[start..index];
        let mut next = index;
        while next < bytes.len() && bytes[next].is_ascii_whitespace() {
            next += 1;
        }
        if next < bytes.len() && bytes[next] == b'(' {
            let mut depth = 0usize;
            let mut commas = 0usize;
            let mut has_arg = false;
            let mut at = next;
            while at < bytes.len() {
                match bytes[at] {
                    b'(' => depth += 1,
                    b')' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            at += 1;
                            break;
                        }
                    }
                    b',' if depth == 1 => commas += 1,
                    ch if !ch.is_ascii_whitespace() && depth == 1 => has_arg = true,
                    _ => {}
                }
                at += 1;
            }
            let arity = if has_arg { commas + 1 } else { 0 };
            out.push((name.to_string(), arity));
            index = at;
        } else {
            index = next.max(index + 1);
        }
    }
    out
}

fn first_provenance(candidate: &DomainCandidate) -> Result<&DomainProvenance, String> {
    candidate
        .provenance
        .first()
        .ok_or_else(|| "candidate has no provenance".to_string())
}

fn rule_predicates(rule: &str) -> Vec<(String, usize)> {
    let builtin: BTreeSet<&str> = [
        "is_a",
        "associative",
        "commutative",
        "idempotent",
        "kind",
        "key",
        "partition",
        "inherits",
        "binds",
    ]
    .into_iter()
    .collect();
    let mut out: Vec<(String, usize)> = calls(rule)
        .into_iter()
        .filter(|(name, _)| !builtin.contains(name.as_str()))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Compile a quarantined lexicon for prose-only sources: typed terms and
/// relations, no laws or rules. It cannot promote or answer as a domain; it
/// preserves the candidate for later expectation/law assembly and audit.
fn build_lexicon_pack(candidate: &DomainCandidate) -> Result<DomainPack, String> {
    let provenance = first_provenance(candidate)?;
    let span = format!("{}:{}", provenance.source, provenance.locator);
    if candidate.concepts.is_empty() {
        return Err("no_typed_vocabulary".to_string());
    }
    let terms: Vec<PackTerm> = candidate
        .concepts
        .iter()
        .map(|concept| PackTerm {
            name: concept.name.clone(),
            kind: concept.kind.clone(),
            span: span.clone(),
        })
        .collect();
    let mut relation_decls: BTreeMap<String, usize> = BTreeMap::new();
    let mut facts: Vec<Fact> = Vec::new();
    for relation in &candidate.relations {
        let pred = normalize_id(&relation.kind);
        if pred.is_empty() {
            continue;
        }
        relation_decls.entry(pred.clone()).or_insert(2);
        facts.push(Fact {
            pred,
            args: vec![relation.from.clone(), relation.to.clone()],
            span: span.clone(),
        });
    }
    for fact in &candidate.facts {
        let pred = normalize_id(&fact.pred);
        if pred.is_empty() || fact.args.is_empty() {
            continue;
        }
        relation_decls.entry(pred.clone()).or_insert(fact.args.len());
        facts.push(Fact {
            pred,
            args: fact.args.clone(),
            span: span.clone(),
        });
    }
    let relations: Vec<Relation> = relation_decls
        .into_iter()
        .map(|(name, arity)| Relation {
            name,
            arity,
            span: span.clone(),
        })
        .collect();
    let pack = DomainPack::compile_parts(
        &format!("lexicon-{}", candidate.name),
        &PackParts {
            terms: &terms,
            relations: &relations,
            facts: &facts,
            ..PackParts::default()
        },
    )
    .map_err(|_| "malformed_pack".to_string())?;
    let parsed = DomainPack::parse(&pack.to_text())?;
    if !parsed.check() || parsed.hash != pack.hash {
        return Err("pack_round_trip".to_string());
    }
    Ok(pack)
}

fn generic_domain_kind(kind: &str) -> bool {
    matches!(
        kind,
        "entity" | "thing" | "example" | "great_example" | "term" | "word" | "concept"
    )
}

fn formula_has_ident(formula: &str, ident: &str) -> bool {
    if ident.len() < 2 {
        return false;
    }
    let lower = ident.to_ascii_lowercase();
    formula.match_indices(&lower).any(|(at, _)| {
        let before = formula[..at].chars().next_back();
        let after = formula[at + lower.len()..].chars().next();
        let boundary = |ch: Option<char>| {
            ch.is_none_or(|ch| !ch.is_alphanumeric() && ch != '_')
        };
        boundary(before) && boundary(after)
    })
}

/// A domain law must be about the candidate's named head or a declared
/// non-generic concept/kind. Rule-local prose terms are not anchors; matching
/// is identifier-bounded so concept `a`/`x` cannot match a letter in a word.
fn law_is_anchored(
    name: &str,
    kind: &str,
    concepts: &[Concept],
    law: &DomainLaw,
) -> bool {
    let formula = law.formula.to_ascii_lowercase();
    if formula_has_ident(&formula, name)
        || (!generic_domain_kind(kind) && formula_has_ident(&formula, kind))
    {
        return true;
    }
    concepts.iter().any(|concept| {
        !generic_domain_kind(&concept.kind)
            && (formula_has_ident(&formula, &concept.name)
                || formula_has_ident(&formula, &concept.kind))
    })
}

fn build_domain_pack(candidate: &DomainCandidate) -> Result<DomainPack, String> {
    let provenance = first_provenance(candidate)?;
    let span = format!("{}:{}", provenance.source, provenance.locator);
    if candidate.concepts.is_empty() {
        return Err("no_typed_vocabulary".to_string());
    }
    if candidate.laws.is_empty() {
        return Err(if matches!(candidate.scope, DomainScope::Scoped { .. }) {
            "description_only".to_string()
        } else {
            "no_laws".to_string()
        });
    }
    for law in &candidate.laws {
        if law.formula.trim().is_empty() {
            return Err("empty_law".to_string());
        }
        if let Some((left, right)) = law.formula.split_once('=')
            && left.trim() == right.trim()
        {
            return Err("tautology".to_string());
        }
        if law.kind == "rule" && !law.formula.contains(":-") {
            return Err("malformed_rule".to_string());
        }
    }
    if generic_domain_kind(&candidate.kind) {
        return Err("untyped_domain_head".to_string());
    }
    if !candidate
        .laws
        .iter()
        .any(|law| law_is_anchored(&candidate.name, &candidate.kind, &candidate.concepts, law))
    {
        return Err("unanchored_theory".to_string());
    }
    let terms: Vec<PackTerm> = candidate
        .concepts
        .iter()
        .map(|concept| PackTerm {
            name: concept.name.clone(),
            kind: concept.kind.clone(),
            span: span.clone(),
        })
        .collect();
    let mut relation_decls: BTreeMap<String, usize> = BTreeMap::new();
    let mut facts: Vec<Fact> = Vec::new();
    for relation in &candidate.relations {
        let pred = normalize_id(&relation.kind);
        if pred.is_empty() {
            continue;
        }
        let arity = 2usize;
        relation_decls.entry(pred.clone()).or_insert(arity);
        facts.push(Fact {
            pred,
            args: vec![relation.from.clone(), relation.to.clone()],
            span: span.clone(),
        });
    }
    for fact in &candidate.facts {
        let pred = normalize_id(&fact.pred);
        if pred.is_empty() || fact.args.is_empty() {
            continue;
        }
        relation_decls.entry(pred.clone()).or_insert(fact.args.len());
        facts.push(Fact {
            pred,
            args: fact.args.clone(),
            span: span.clone(),
        });
    }
    let mut rules: Vec<RuleDecl> = Vec::new();
    for law in &candidate.laws {
        if law.kind == "rule" {
            let text = law.formula.trim().trim_end_matches('.').to_string();
            for (pred, arity) in rule_predicates(&text) {
                relation_decls.entry(pred).or_insert(arity);
            }
            rules.push(RuleDecl {
                text,
                span: span.clone(),
                premise: String::new(),
                conclusion: String::new(),
            });
        }
        facts.push(Fact {
            pred: "holds_law".to_string(),
            args: vec![candidate.name.clone(), law.name.clone()],
            span: span.clone(),
        });
    }
    relation_decls.insert("holds_law".to_string(), 2);
    relation_decls.insert("lawful".to_string(), 1);
    rules.push(RuleDecl {
        text: "lawful(?x) :- holds_law(?x, ?law)".to_string(),
        span: span.clone(),
        premise: String::new(),
        conclusion: String::new(),
    });
    let relations: Vec<Relation> = relation_decls
        .into_iter()
        .map(|(name, arity)| Relation {
            name,
            arity,
            span: span.clone(),
        })
        .collect();
    let pack = DomainPack::compile_parts(
        &format!("domain-{}", candidate.name),
        &PackParts {
            terms: &terms,
            relations: &relations,
            facts: &facts,
            rules: &rules,
            ..PackParts::default()
        },
    )
    .map_err(|_| "malformed_pack".to_string())?;
    let parsed = DomainPack::parse(&pack.to_text())?;
    if !parsed.check() || parsed.hash != pack.hash {
        return Err("pack_round_trip".to_string());
    }
    if !pack.derives("lawful", &[candidate.name.as_str()]) {
        return Err("no_derivation".to_string());
    }
    let names: Vec<&str> = candidate
        .concepts
        .iter()
        .map(|concept| concept.name.as_str())
        .collect();
    for law in candidate.laws.iter().filter(|law| law.kind == "rule") {
        let head = law.formula.split(":-").next().unwrap_or("").trim();
        let Some(pred) = head.split('(').next().map(normalize_id) else {
            return Err("malformed_rule".to_string());
        };
        let arity = head
            .find('(')
            .and_then(|at| {
                let tail = &head[at..];
                tail.rfind(')').map(|end| &tail[1..end])
            })
            .map(|args| {
                if args.trim().is_empty() {
                    0
                } else {
                    args.matches(',').count() + 1
                }
            })
            .unwrap_or(0);
        let mut derived = false;
        if arity == 0 {
            derived = pack.derives(&pred, &[]);
        } else if arity == 1 {
            for name in &names {
                if pack.derives(&pred, &[name]) {
                    derived = true;
                    break;
                }
            }
        } else if arity == 2 {
            'outer: for left in &names {
                for right in &names {
                    if pack.derives(&pred, &[left, right]) {
                        derived = true;
                        break 'outer;
                    }
                }
            }
        }
        if !derived {
            return Err(format!("no_derivation:{pred}"));
        }
    }
    if !matches!(candidate.scope, DomainScope::Scoped { .. })
        && !candidate.licensed_quotes.is_empty()
        && candidate
            .licensed_quotes
            .iter()
            .any(|quote| quote.license.trim().is_empty())
    {
        return Err("unlicensed_source".to_string());
    }
    Ok(pack)
}

fn shape_expectations(dir: &Path) -> Result<Vec<TypedExpectation>, String> {
    let Some(shape_model) = crate::model::load(dir)? else {
        return Ok(Vec::new());
    };
    let shape_model_id = shape_model.model_id.clone();
    let mut out = Vec::new();
    for shape in shape_model
        .shapes
        .iter()
        .filter(|shape| shape.scheme == "construction")
    {
        let shape_name = shape
            .pattern
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("construction");
        if shape_name == "generalized_loop" {
            continue;
        }
        let Some(provenance) = shape.provenance.first() else {
            continue;
        };
        let provenance = DomainProvenance {
            source: provenance.source.clone(),
            source_hash: provenance.source_hash.clone(),
            kind: provenance.kind.clone(),
            locator: provenance.locator.clone(),
            license: String::new(),
        };
        for (role, expected_kind) in &shape.slots {
            if !matches!(
                role.as_str(),
                "state" | "input" | "rules" | "render" | "running"
            ) {
                continue;
            }
            out.push(
                TypedExpectation {
                    id: String::new(),
                    origin: format!("shape:{}", shape.id),
                    origin_model_id: Some(shape_model_id.clone()),
                    kind: "construction_role".to_string(),
                    host_kind: shape_name.to_string(),
                    role: role.clone(),
                    expected_kind: expected_kind.clone(),
                    satisfied_by: None,
                    provenance: provenance.clone(),
                }
                .seal(),
            );
        }
    }
    Ok(out)
}

fn match_expectation(
    candidate: &DomainCandidate,
    expectation: &TypedExpectation,
) -> Option<String> {
    if expectation.kind == "construction_role" {
        let role = normalize_id(&expectation.role);
        for concept in &candidate.concepts {
            let role_named = concept.name == role
                || concept.name.contains(&role)
                || role.contains(&concept.name);
            if !role_named {
                continue;
            }
            if concept.name == role {
                return Some(format!(
                    "construction_role:{}={}",
                    expectation.role, concept.name
                ));
            }
            if kind_compatible(&expectation.expected_kind, &concept.kind) {
                return Some(format!(
                    "construction_role:{}~{}({})",
                    expectation.role, concept.name, concept.kind
                ));
            }
        }
        for signature in &candidate.signatures {
            if signature.name == expectation.role {
                return Some(format!(
                    "construction_role:{}={}",
                    expectation.role, signature.name
                ));
            }
        }
        for relation in &candidate.relations {
            if relation.to == expectation.role || relation.kind == expectation.role {
                return Some(format!(
                    "construction_role:{}<={}:{}",
                    expectation.role, relation.kind, relation.to
                ));
            }
        }
        return None;
    }
    let host_ok = candidate.kind == expectation.host_kind
        || candidate
            .concepts
            .iter()
            .any(|concept| concept.name == expectation.host_kind)
        || candidate.relations.iter().any(|relation| {
            (relation.kind == "specializes" || relation.kind == "is_a")
                && relation.from == candidate.name
                && relation.to == expectation.host_kind
        });
    if !host_ok {
        return None;
    }
    for relation in &candidate.relations {
        if relation.from != candidate.name {
            continue;
        }
        let role_matches = relation.to == expectation.role
            || (relation.kind == expectation.role && relation.to == expectation.role);
        if !role_matches
            || !matches!(
                relation.kind.as_str(),
                "has_component" | "uses" | "requires"
            )
        {
            continue;
        }
        let actual_kind = candidate
            .concepts
            .iter()
            .find(|concept| concept.name == relation.to)
            .map(|concept| concept.kind.as_str())
            .unwrap_or(relation.to.as_str());
        if kind_compatible(&expectation.expected_kind, actual_kind) {
            return Some(format!("component:{}={}", expectation.role, actual_kind));
        }
    }
    // A prose rule/fact can fill a component expectation without a synthetic
    // relation: e.g. `classified_as(ground, wet) :- ...` fills role `ground`
    // of kind `wet` when the host concept kind matches.
    let atom_matches = |pred: &str, args: &[String]| {
        let expected_pred = if expectation.role.ends_with("_property") {
            "has_property"
        } else {
            "classified_as"
        };
        pred == expected_pred
            && args.len() == 2
            && args[0] == expectation.role
            && kind_compatible(&expectation.expected_kind, &args[1])
    };
    for fact in &candidate.facts {
        if atom_matches(&fact.pred, &fact.args) {
            return Some(format!("fact:{}={}", expectation.role, fact.args[1]));
        }
    }
    for law in candidate.laws.iter().filter(|law| law.kind == "rule") {
        let head = law.formula.split(":-").next().unwrap_or("").trim();
        if let Some((pred, args)) = parse_rule_atom(head)
            && atom_matches(&pred, &args)
        {
            return Some(format!("rule:{}={}", expectation.role, args[1]));
        }
    }
    None
}

fn parse_rule_atom(text: &str) -> Option<(String, Vec<String>)> {
    let text = text.trim();
    let open = text.find('(')?;
    let close = text.rfind(')')?;
    if close <= open {
        return None;
    }
    let pred = normalize_id(text[..open].trim());
    let args = text[open + 1..close]
        .split(',')
        .map(|arg| normalize_id(arg.trim()))
        .collect::<Vec<_>>();
    if pred.is_empty() || args.is_empty() || args.iter().any(String::is_empty) {
        return None;
    }
    Some((pred, args))
}

fn replay_domain_model(old: &DomainModel, new: &DomainModel) -> Result<(), String> {
    old.verify()?;
    for old_domain in &old.domains {
        let Some(new_domain) = new.domains.iter().find(|domain| domain.id == old_domain.id) else {
            return Err(format!("replay: domain `{}` disappeared", old_domain.id));
        };
        if new_domain.pack_text != old_domain.pack_text
            || new_domain.concepts != old_domain.concepts
            || new_domain.laws != old_domain.laws
        {
            return Err(format!("replay: domain `{}` changed theory", old_domain.id));
        }
        for provenance in &old_domain.provenance {
            if !new_domain.provenance.contains(provenance) {
                return Err(format!(
                    "replay: domain `{}` lost provenance",
                    old_domain.id
                ));
            }
        }
    }
    for old_expectation in &old.expectations {
        let Some(new_expectation) = new
            .expectations
            .iter()
            .find(|expectation| expectation.id == old_expectation.id)
        else {
            return Err(format!(
                "replay: expectation `{}` disappeared",
                old_expectation.id
            ));
        };
        if old_expectation.satisfied_by.is_some()
            && new_expectation.satisfied_by != old_expectation.satisfied_by
        {
            return Err(format!(
                "replay: expectation `{}` lost its promotion",
                old_expectation.id
            ));
        }
    }
    for old_plan in &old.plans {
        if !new
            .plans
            .iter()
            .any(|plan| plan.plan_id == old_plan.plan_id)
        {
            return Err(format!("replay: plan `{}` disappeared", old_plan.plan_id));
        }
    }
    for old_link in &old.links {
        if !new.links.contains(old_link) {
            return Err(format!(
                "replay: cross-link for `{}` disappeared",
                old_link.domain_id
            ));
        }
    }
    Ok(())
}

fn extract_guided(
    key: &str,
    kind: &str,
    content: &str,
    hash: &str,
    shape_model: Option<&crate::model::ShapeModel>,
) -> Result<(Vec<Result<ExtractedSource, String>>, usize), String> {
    if let Some(shape_model) = shape_model {
        let sections: Vec<_> = shape_model
            .sections
            .iter()
            .filter(|section| {
                section.source == key
                    && section.source_hash == hash
                    && section.has_domain_form()
            })
            .cloned()
            .collect();
        if !sections.is_empty() {
            let lines: Vec<&str> = content.lines().collect();
            let mut extractions = Vec::new();
            for section in &sections {
                let start = section.start_line.saturating_sub(1).min(lines.len());
                let end = section.end_line.min(lines.len());
                if start >= end {
                    continue;
                }
                let slice = lines[start..end].join("\n");
                extractions.push(extract_source_at(
                    &slice,
                    key,
                    hash,
                    kind,
                    section.start_line.saturating_sub(1),
                    true,
                ));
            }
            if !extractions.is_empty() {
                return Ok((extractions, sections.len()));
            }
        }
    }
    Ok((vec![extract_source(content, key, hash, kind)], 0))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BlessedProof {
    pub pred: String,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BlessedEntry {
    pub id: String,
    pub kind: String,
    pub pack: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub curator: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub held_out: Vec<BlessedProof>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BlessedCatalog {
    pub version: u32,
    #[serde(default)]
    pub blessed: Vec<BlessedEntry>,
}

/// Load trusted branch packs from a blessed catalog file. Every entry must
/// carry license/curator/source metadata; missing packs or duplicate ids refuse.
pub fn blessed_catalog_inputs(catalog_path: &Path) -> Result<Vec<TrainInput>, String> {
    let text = fs::read_to_string(catalog_path)
        .map_err(|error| format!("{}: {error}", catalog_path.display()))?;
    let catalog: BlessedCatalog = serde_json::from_str(&text)
        .map_err(|error| format!("{} is corrupt: {error}", catalog_path.display()))?;
    if catalog.version != 1 {
        return Err(format!(
            "blessed catalog: unsupported version {}",
            catalog.version
        ));
    }
    let base = catalog_path.parent().unwrap_or(Path::new("."));
    let mut ids = BTreeSet::new();
    for entry in &catalog.blessed {
        if entry.id.trim().is_empty() || !ids.insert(entry.id.clone()) {
            return Err(format!(
                "blessed catalog: invalid or duplicate id `{}`",
                entry.id
            ));
        }
    }
    let mut out = Vec::new();
    for entry in catalog.blessed {
        if entry.kind != "branch" {
            continue;
        }
        if entry.license.trim().is_empty()
            || entry.curator.trim().is_empty()
            || entry.source.trim().is_empty()
            || entry.parent.as_deref().is_none_or(str::is_empty)
        {
            return Err(format!(
                "blessed catalog: branch `{}` needs license, curator, source, and parent",
                entry.id
            ));
        }
        if entry.source.starts_with("library:") && entry.source_url.trim().is_empty() {
            return Err(format!(
                "blessed catalog: library branch `{}` needs a source_url",
                entry.id
            ));
        }
        let Some(parent) = entry.parent.as_deref() else {
            continue;
        };
        if parent == entry.id || !ids.contains(parent) {
            return Err(format!(
                "blessed catalog: branch `{}` names unknown parent `{parent}`",
                entry.id
            ));
        }
        if entry.held_out.is_empty() {
            return Err(format!(
                "blessed catalog: branch `{}` needs at least one held-out proof",
                entry.id
            ));
        }
        let pack_path = if Path::new(&entry.pack).is_absolute() {
            PathBuf::from(&entry.pack)
        } else {
            base.join(&entry.pack)
        };
        let content = fs::read_to_string(&pack_path)
            .map_err(|error| format!("blessed pack {}: {error}", pack_path.display()))?;
        let pack = DomainPack::parse(&content)
            .map_err(|reason| format!("blessed pack {}: {reason}", pack_path.display()))?;
        if !pack.check() {
            return Err(format!("blessed pack {} hash mismatch", pack_path.display()));
        }
        for proof in &entry.held_out {
            let pred = proof.pred.trim();
            let args: Vec<&str> = proof.args.iter().map(String::as_str).collect();
            if pred.is_empty() || !pack.derives(pred, &args) {
                return Err(format!(
                    "blessed catalog: branch `{}` held-out proof `{pred}({})` failed",
                    entry.id,
                    proof.args.join(", ")
                ));
            }
        }
        out.push(TrainInput {
            key: format!("blessed:{}", entry.id),
            path: pack_path,
            kind: "blessed".to_string(),
            content: Ok(content),
        });
    }
    Ok(out)
}

fn extract_blessed_source(
    text: &str,
    key: &str,
    hash: &str,
    kind: &str,
) -> Result<ExtractedSource, String> {
    let pack = DomainPack::parse(text)
        .map_err(|reason| format!("blessed domain pack {key}: {reason}"))?;
    if !pack.check() {
        return Err(format!("blessed domain pack {key} hash mismatch"));
    }
    let main_name = normalize_id(&pack.name);
    let expectations: Vec<TypedExpectation> = pack
        .role_expectations()
        .into_iter()
        .filter_map(|(host, role, expected)| {
            let host = normalize_id(&host);
            let role = normalize_id(&role);
            let expected = normalize_id(&expected);
            if host.is_empty() || role.is_empty() || expected.is_empty() {
                return None;
            }
            Some(
                TypedExpectation {
                    id: String::new(),
                    origin: key.to_string(),
                    origin_model_id: None,
                    kind: "component".to_string(),
                    host_kind: host,
                    role,
                    expected_kind: expected,
                    satisfied_by: None,
                    provenance: DomainProvenance {
                        source: key.to_string(),
                        source_hash: hash.to_string(),
                        kind: kind.to_string(),
                        locator: "fact:expects".to_string(),
                        license: "curated".to_string(),
                    },
                }
                .seal(),
            )
        })
        .collect();
    let mut concepts: BTreeMap<String, Concept> = BTreeMap::new();
    for (name, kind) in pack.terms() {
        add_concept(
            &mut concepts,
            Concept {
                name: normalize_id(&name),
                kind: normalize_id(&kind),
            },
        );
    }
    if !concepts.contains_key(&main_name) {
        add_concept(
            &mut concepts,
            Concept {
                name: main_name.clone(),
                kind: "structure".to_string(),
            },
        );
    }
    let relation_preds = [
        "has_component",
        "specializes",
        "is_a",
        "uses",
        "requires",
        "part_of",
    ];
    let mut relations = Vec::new();
    let mut facts = Vec::new();
    let mut laws = Vec::new();
    for (pred, args) in pack.fact_rows() {
        let pred_id = normalize_id(&pred);
        if pred_id == "kind" || pred_id == "expects" {
            continue;
        }
        if relation_preds.contains(&pred_id.as_str()) && args.len() == 2 {
            let from = normalize_id(&args[0]);
            let to = normalize_id(&args[1]);
            if !from.is_empty() && !to.is_empty() {
                add_relation(
                    &mut relations,
                    DomainRelation {
                        kind: pred_id,
                        from,
                        to,
                    },
                );
            }
        } else if !pred_id.is_empty() && !args.is_empty() {
            let normalized_args: Vec<String> = args.iter().map(|arg| normalize_id(arg)).collect();
            if normalized_args.iter().any(String::is_empty) {
                continue;
            }
            add_fact(
                &mut facts,
                DomainFact {
                    pred: pred_id,
                    args: normalized_args.clone(),
                },
            );
            for arg in normalized_args {
                add_concept(
                    &mut concepts,
                    Concept {
                        name: arg,
                        kind: "entity".to_string(),
                    },
                );
            }
        }
    }
    for (index, (_span, formula)) in pack.rules().into_iter().enumerate() {
        add_law(
            &mut laws,
            DomainLaw {
                name: format!("rule_{}", index + 1),
                formula,
                kind: "rule".to_string(),
            },
        );
    }
    let main_kind = concepts
        .get(&main_name)
        .map(|concept| concept.kind.clone())
        .unwrap_or_else(|| "structure".to_string());
    let mut candidate = DomainCandidate {
        id: String::new(),
        name: main_name,
        display: pack.name.replace('-', " "),
        kind: main_kind,
        concepts: concepts.into_values().collect(),
        signatures: Vec::new(),
        laws,
        relations,
        facts,
        pack_name: None,
        pack_text: None,
        pack_hash: None,
        tier: DOMAIN_TIER_INFERRED.to_string(),
        scope: DomainScope::Shared,
        status: "quarantined".to_string(),
        cause: None,
        expectation_id: None,
        licensed_quotes: Vec::new(),
        admission: None,
        provenance: vec![DomainProvenance {
            source: key.to_string(),
            source_hash: hash.to_string(),
            kind: kind.to_string(),
            locator: format!("pack:{:016x}", pack.hash),
            license: "curated".to_string(),
        }],
    };
    seal_candidate(&mut candidate);
    Ok(ExtractedSource {
        candidate: Some(candidate),
        expectations,
        refusal: None,
        evidence: None,
    })
}

fn core_expectations(path: &Path) -> Result<Vec<TypedExpectation>, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let pack = DomainPack::parse(&text)
        .map_err(|reason| format!("core domain pack {}: {reason}", path.display()))?;
    if !pack.check() {
        return Err(format!("core domain pack {} hash mismatch", path.display()));
    }
    let hash = format!("{:016x}", pack.hash);
    let source = path.display().to_string();
    let mut out = Vec::new();
    for (host, role, expected) in pack.role_expectations() {
        let host = normalize_id(&host);
        let role = normalize_id(&role);
        let expected = normalize_id(&expected);
        if host.is_empty() || role.is_empty() || expected.is_empty() {
            continue;
        }
        out.push(
            TypedExpectation {
                id: String::new(),
                origin: format!("core:{}", pack.name),
                origin_model_id: None,
                kind: "component".to_string(),
                host_kind: host,
                role,
                expected_kind: expected,
                satisfied_by: None,
                provenance: DomainProvenance {
                    source: source.clone(),
                    source_hash: hash.clone(),
                    kind: "core".to_string(),
                    locator: "fact:expects".to_string(),
                    license: "curated".to_string(),
                },
            }
            .seal(),
        );
    }
    Ok(out)
}

pub fn train_domains(
    dir: &Path,
    inputs: Vec<TrainInput>,
) -> Result<DomainTrainReport, String> {
    train_domains_with_core(dir, inputs, None)
}

pub fn train_domains_with_core(
    dir: &Path,
    inputs: Vec<TrainInput>,
    core: Option<&Path>,
) -> Result<DomainTrainReport, String> {
    train_domains_with_seeds(dir, inputs, core, None)
}

pub fn train_domains_with_seeds(
    dir: &Path,
    mut inputs: Vec<TrainInput>,
    core: Option<&Path>,
    blessed_catalog: Option<&Path>,
) -> Result<DomainTrainReport, String> {
    let mut blessed_packs = 0usize;
    if let Some(catalog) = blessed_catalog {
        let blessed = blessed_catalog_inputs(catalog)?;
        blessed_packs = blessed.len();
        inputs.extend(blessed);
    }
    if inputs.is_empty() {
        return Err("no supported domain sources to train".to_string());
    }
    let existing = load_domain_model(dir)?;
    let mut manifest = load_domain_manifest(dir)?.unwrap_or_default();
    let cache_valid = existing.as_ref().is_some_and(|model| {
        manifest.extractor == DOMAIN_EXTRACTOR && manifest.model_id == model.model_id
    });
    if !cache_valid {
        manifest.sources.clear();
        manifest.extractor = DOMAIN_EXTRACTOR.to_string();
    }
    let old_model = existing.clone();
    let old_id = existing.as_ref().map(|model| model.model_id.clone());
    let mut model = existing.unwrap_or_else(DomainModel::empty);
    let shape_model = crate::model::load(dir)?;
    inputs.sort_by(|left, right| left.key.cmp(&right.key));
    let mut report = DomainTrainReport {
        model_id: model.model_id.clone(),
        parent_id: model.parent_id.clone(),
        blessed_packs,
        domains_total: model.domains.len(),
        model_path: domain_paths(dir).0,
        manifest_path: domain_paths(dir).1,
        ..DomainTrainReport::default()
    };
    let mut dirty = !cache_valid;
    let core_path = match core {
        Some(path) => Some(path.to_path_buf()),
        None => std::env::var_os("RHEO_DOMAIN_CORE")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from),
    };
    if let Some(path) = &core_path {
        for expectation in core_expectations(path)? {
            if !model
                .expectations
                .iter()
                .any(|existing| existing.id == expectation.id)
            {
                model.expectations.push(expectation);
                report.expectations_added += 1;
                report.core_expectations += 1;
                dirty = true;
            }
        }
    }
    let mut witness_digests = Vec::new();
    let mut plan_ids = Vec::new();
    // Expectations are knowledge, not a per-source side effect: collect all
    // new expectations and construction-shape role expectations before any
    // candidate is tested for promotion.
    for input in &inputs {
        let Ok(content) = &input.content else {
            continue;
        };
        let hash = crate::session::content_digest(content.as_bytes());
        let already = learn::cache_hit(
            cache_valid,
            &manifest.sources,
            &input.key,
            &hash,
            &input.kind,
            DOMAIN_EXTRACTOR,
            |trained| (&trained.hash, &trained.kind, &trained.extractor),
        );
        if already {
            continue;
        }
        if let Ok(extracted) =
            extract_source_without_inferences(content, &input.key, &hash, &input.kind)
        {
            for expectation in extracted.expectations {
                if !model
                    .expectations
                    .iter()
                    .any(|existing| existing.id == expectation.id)
                {
                    model.expectations.push(expectation);
                    report.expectations_added += 1;
                    dirty = true;
                }
            }
        }
    }
    for expectation in shape_expectations(dir)? {
        if let Some(existing) = model
            .expectations
            .iter_mut()
            .find(|existing| existing.id == expectation.id)
        {
            if existing.origin_model_id != expectation.origin_model_id {
                existing.origin_model_id = expectation.origin_model_id.clone();
                dirty = true;
            }
        } else {
            model.expectations.push(expectation);
            report.expectations_added += 1;
            dirty = true;
        }
    }
    for input in inputs {
        let content = match input.content {
            Ok(text) => text,
            Err(reason) => {
                report.refused += 1;
                *report.refused_causes.entry(reason).or_default() += 1;
                continue;
            }
        };
        let hash = crate::session::content_digest(content.as_bytes());
        if learn::cache_hit(
            cache_valid,
            &manifest.sources,
            &input.key,
            &hash,
            &input.kind,
            DOMAIN_EXTRACTOR,
            |trained| (&trained.hash, &trained.kind, &trained.extractor),
        ) {
            report.skipped += 1;
            continue;
        }
        let (mut extractions, guided_sections) =
            extract_guided(&input.key, &input.kind, &content, &hash, shape_model.as_ref())?;
        if input.kind != "blessed" {
            let proposal_path = input
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .map(|name| {
                    input
                        .path
                        .with_file_name(format!("{name}.proposals.json"))
                });
            let proposals = proposal_path
                .as_deref()
                .filter(|path| path.is_file());
            if let Some(book) = crate::domain_induct::ingest_book_with_proposals(
                &content,
                &input.key,
                &hash,
                &input.kind,
                proposals,
            ) {
                extractions.push(Ok(ExtractedSource {
                    candidate: Some(book.candidate),
                    expectations: Vec::new(),
                    refusal: None,
                    evidence: Some(book.evidence),
                }));
            }
        }
        if guided_sections > 0 {
            report.guided_sources += 1;
            report.guided_sections += guided_sections;
        }
        dirty = true;
        let old_auto_domains: Vec<(String, String)> = model
            .domains
            .iter()
            .filter(|domain| {
                !model.is_retracted(&domain.id)
                    && auto_domain_from_source(&model, domain, &input.key)
            })
            .map(|domain| (domain.id.clone(), domain.name.clone()))
            .collect();
        let mut active_auto_names: BTreeSet<String> = BTreeSet::new();
        let before_refused = report.refused;
        let before_auto_admitted = report.auto_admitted;
        let before_auto_quarantined = report.auto_quarantined;
        let before_auto_retracted = report.auto_retracted;
        let before_held_out_checked = report.held_out_checked;
        let before_held_out_matched = report.held_out_matched;
        let before_causes = report.refused_causes.clone();
        let mut candidates_seen = 0usize;
        let mut promoted_here = 0usize;
        let mut quarantined_here = 0usize;
        for extracted_result in extractions {
            let extracted = match extracted_result {
                Ok(extracted) => extracted,
                Err(reason) => {
                    report.refused += 1;
                    *report.refused_causes.entry(reason).or_default() += 1;
                    continue;
                }
            };
            if let Some(cause) = extracted.refusal {
                report.refused += 1;
                *report.refused_causes.entry(cause).or_default() += 1;
                continue;
            }
            if let Some(evidence) = extracted.evidence.clone() {
                let id = evidence.compute_id();
                if model.evidence.insert(id, evidence).is_none() {
                    dirty = true;
                }
            }
        let mut added_expectations = 0usize;
        for expectation in extracted.expectations {
            if !model
                .expectations
                .iter()
                .any(|existing| existing.id == expectation.id)
            {
                model.expectations.push(expectation);
                added_expectations += 1;
            }
        }
        report.expectations_added += added_expectations;
        if added_expectations > 0 {
            dirty = true;
        }
        if let Some(mut candidate) = extracted.candidate {
            candidates_seen += 1;
            if let Some(existing) = model
                .candidates
                .iter_mut()
                .find(|existing| existing.id == candidate.id)
            {
                let before = existing.provenance.len();
                existing.provenance.extend(candidate.provenance);
                existing.provenance.sort();
                existing.provenance.dedup();
                if existing.provenance.len() != before {
                    dirty = true;
                }
                continue;
            }
            let auto_evidence = candidate
                .admission
                .as_ref()
                .and_then(|evidence_id| model.evidence.get(evidence_id))
                .cloned();
            let mut auto_supersede = None;
            let mut auto_expectation = None;
            if let Some(admission) = &auto_evidence {
                report.auto_candidates += 1;
                report.held_out_checked += admission.held_out_blocks;
                report.held_out_matched += admission.held_out_matched;
                let plan = crate::domain_induct::plan_auto_admission(
                    &candidate,
                    admission,
                    &input.key,
                    &model,
                );
                for (old_id, reason) in &plan.retractions {
                    if model.retract(old_id, reason).is_ok() {
                        report.auto_retracted += 1;
                    }
                }
                auto_supersede = plan.supersede.clone();
                if let Some(cause) = plan.cause.clone() {
                    if let Ok(pack) = build_lexicon_pack(&candidate) {
                        candidate.pack_name = Some(format!("lexicon-{}", candidate.name));
                        candidate.pack_hash = Some(pack.hash);
                        candidate.pack_text = Some(pack.to_text());
                    }
                    candidate.status = "quarantined".to_string();
                    candidate.cause = Some(cause);
                    report.quarantined += 1;
                    quarantined_here += 1;
                    report.auto_quarantined += 1;
                    report.quarantined_ids.push(candidate.id.clone());
                    model.candidates.push(candidate);
                    dirty = true;
                    continue;
                }
                auto_expectation = plan.expectation;
            }
            // Cross-source counterexample scan: same concept name with a
            // different kind, or same law/subject with a different formula.
            let conflict = model.domains.iter().find_map(|domain| {
                if domain.name == candidate.name && domain.kind != candidate.kind {
                    return Some(format!("counterexample:{}:{}", candidate.name, domain.name));
                }
                for law in &candidate.laws {
                    for old in &domain.laws {
                        if old.name == law.name
                            && old.kind == law.kind
                            && old.formula != law.formula
                            && domain.name == candidate.name
                        {
                            return Some(format!("counterexample:{}:{}", candidate.name, law.name));
                        }
                    }
                }
                None
            });
            if let Some(reason) = conflict {
                candidate.status = "refused".to_string();
                candidate.cause = Some(reason.clone());
                model.candidates.push(candidate);
                report.refused += 1;
                *report.refused_causes.entry(reason).or_default() += 1;
                dirty = true;
            } else if candidate.laws.is_empty() {
                match build_lexicon_pack(&candidate) {
                    Ok(pack) => {
                        candidate.pack_name = Some(format!("lexicon-{}", candidate.name));
                        candidate.pack_hash = Some(pack.hash);
                        candidate.pack_text = Some(pack.to_text());
                        candidate.status = "quarantined".to_string();
                        candidate.cause = Some("no_laws".to_string());
                        report.quarantined += 1;
                        quarantined_here += 1;
                        report.quarantined_ids.push(candidate.id.clone());
                        model.candidates.push(candidate);
                        dirty = true;
                    }
                    Err(reason) => {
                        candidate.status = "refused".to_string();
                        candidate.cause = Some(reason.clone());
                        model.candidates.push(candidate);
                        report.refused += 1;
                        *report.refused_causes.entry(reason).or_default() += 1;
                        dirty = true;
                    }
                }
            } else {
                match build_domain_pack(&candidate) {
                    Err(reason) => {
                        candidate.status = "refused".to_string();
                        candidate.cause = Some(reason.clone());
                        model.candidates.push(candidate);
                        report.refused += 1;
                        *report.refused_causes.entry(reason).or_default() += 1;
                        dirty = true;
                    }
                    Ok(pack) => {
                        candidate.pack_name = Some(format!("domain-{}", candidate.name));
                        candidate.pack_hash = Some(pack.hash);
                        candidate.pack_text = Some(pack.to_text());
                        if let Some(expectation) = auto_expectation.clone()
                            && !model
                                .expectations
                                .iter()
                                .any(|existing| existing.id == expectation.id)
                        {
                            model.expectations.push(expectation);
                            report.expectations_added += 1;
                        }
                        let self_expectation = candidate
                            .provenance
                            .first()
                            .map(|provenance| provenance.source.clone())
                            .unwrap_or_default();
                        let matched: Vec<(TypedExpectation, String)> = model
                            .expectations
                            .iter()
                            .filter(|expectation| {
                                expectation.origin != self_expectation
                                    && !expectation
                                        .origin
                                        .starts_with(&format!("source:{self_expectation}:"))
                            })
                            .filter_map(|expectation| {
                                match_expectation(&candidate, expectation)
                                    .map(|witness| (expectation.clone(), witness))
                            })
                            .collect();
                        if let Some((expectation, witness)) = matched.first().cloned() {
                            let mut domain = DomainRecord {
                                id: String::new(),
                                name: candidate.name.clone(),
                                display: candidate.display.clone(),
                                kind: candidate.kind.clone(),
                                concepts: candidate.concepts.clone(),
                                signatures: candidate.signatures.clone(),
                                laws: candidate.laws.clone(),
                                relations: candidate.relations.clone(),
                                facts: candidate.facts.clone(),
                                pack_name: candidate.pack_name.clone().unwrap_or_default(),
                                pack_text: candidate.pack_text.clone().unwrap_or_default(),
                                pack_hash: pack.hash,
                                tier: candidate.tier.clone(),
                                scope: candidate.scope.clone(),
                                provenance: candidate.provenance.clone(),
                                licensed_quotes: candidate.licensed_quotes.clone(),
                                admission: candidate.admission.clone(),
                                expectation_id: expectation.id.clone(),
                                receipt_id: String::new(),
                            };
                            seal_domain(&mut domain);
                            seal_candidate(&mut candidate);
                            let mut plan = ModelPlan {
                                plan_id: String::new(),
                                model_id: String::new(),
                                candidate_id: candidate.id.clone(),
                                domain_id: domain.id.clone(),
                                expectation_id: expectation.id.clone(),
                                expectation_kind: expectation.kind.clone(),
                                expectation_role: expectation.role.clone(),
                                witness: witness.clone(),
                                source_hash: hash.clone(),
                                outcome: "promoted".to_string(),
                            };
                            plan.plan_id = plan.compute_id();
                            domain.receipt_id = plan.plan_id.clone();
                            candidate.status = "promoted".to_string();
                            candidate.cause = None;
                            candidate.expectation_id = Some(expectation.id.clone());
                            if !model.domains.iter().any(|old| old.id == domain.id) {
                                model.domains.push(domain.clone());
                            }
                            if auto_evidence.is_some() {
                                report.auto_admitted += 1;
                                active_auto_names.insert(domain.name.clone());
                                if let Some(old_id) = auto_supersede.clone()
                                    && old_id != domain.id
                                    && model.retract(&old_id, "auto_superseded").is_ok()
                                {
                                    report.auto_retracted += 1;
                                }
                            }
                            if let Some(stored) = model
                                .expectations
                                .iter_mut()
                                .find(|stored| stored.id == expectation.id)
                            {
                                stored.satisfied_by = Some(domain.id.clone());
                            }
                            if let Some(shape_id) = expectation.origin.strip_prefix("shape:") {
                                let link = CrossLink {
                                    kind: "fills_shape_role".to_string(),
                                    domain_id: domain.id.clone(),
                                    expectation_id: expectation.id.clone(),
                                    shape_id: shape_id.to_string(),
                                    shape_model_id: expectation
                                        .origin_model_id
                                        .clone()
                                        .unwrap_or_default(),
                                    witness: witness.clone(),
                                };
                                if !model.links.contains(&link) {
                                    model.links.push(link);
                                }
                            }
                            model.candidates.push(candidate);
                            plan_ids.push(plan.plan_id.clone());
                            model.plans.push(plan);
                            for (extra_expectation, extra_witness) in matched.iter().skip(1) {
                                if let Some(stored) = model
                                    .expectations
                                    .iter_mut()
                                    .find(|stored| stored.id == extra_expectation.id)
                                {
                                    stored.satisfied_by = Some(domain.id.clone());
                                }
                                let mut extra_plan = ModelPlan {
                                    plan_id: String::new(),
                                    model_id: String::new(),
                                    candidate_id: model
                                        .candidates
                                        .last()
                                        .map(|candidate| candidate.id.clone())
                                        .unwrap_or_default(),
                                    domain_id: domain.id.clone(),
                                    expectation_id: extra_expectation.id.clone(),
                                    expectation_kind: extra_expectation.kind.clone(),
                                    expectation_role: extra_expectation.role.clone(),
                                    witness: extra_witness.clone(),
                                    source_hash: hash.clone(),
                                    outcome: "promoted".to_string(),
                                };
                                extra_plan.plan_id = extra_plan.compute_id();
                                plan_ids.push(extra_plan.plan_id.clone());
                                model.plans.push(extra_plan);
                                if let Some(shape_id) =
                                    extra_expectation.origin.strip_prefix("shape:")
                                {
                                    let link = CrossLink {
                                        kind: "fills_shape_role".to_string(),
                                        domain_id: domain.id.clone(),
                                        expectation_id: extra_expectation.id.clone(),
                                        shape_id: shape_id.to_string(),
                                        shape_model_id: extra_expectation
                                            .origin_model_id
                                            .clone()
                                            .unwrap_or_default(),
                                        witness: extra_witness.clone(),
                                    };
                                    if !model.links.contains(&link) {
                                        model.links.push(link);
                                    }
                                }
                            }
                            report.promoted += 1;
                            promoted_here += 1;
                            report.promoted_ids.push(domain.id.clone());
                            for quote in &domain.licensed_quotes {
                                if !model.licensed_quotes.contains(quote) {
                                    model.licensed_quotes.push(quote.clone());
                                }
                            }
                        } else {
                            let cause = if auto_evidence.is_some() {
                                "router_expectation_mismatch"
                            } else if model.expectations.is_empty() {
                                "no_expectation"
                            } else {
                                "type_mismatch"
                            };
                            candidate.status = "quarantined".to_string();
                            candidate.cause = Some(cause.to_string());
                            report.quarantined += 1;
                            quarantined_here += 1;
                            if auto_evidence.is_some() {
                                report.auto_quarantined += 1;
                            }
                            report.quarantined_ids.push(candidate.id.clone());
                            model.candidates.push(candidate);
                        }
                        dirty = true;
                    }
                }
            }
        }
        }
        for (old_id, old_name) in &old_auto_domains {
            if model.is_retracted(old_id) || active_auto_names.contains(old_name) {
                continue;
            }
            if model.domains.iter().any(|domain| domain.id == *old_id)
                && model.retract(old_id, "auto_revalidation_failed").is_ok()
            {
                report.auto_retracted += 1;
                dirty = true;
            }
        }
        let refused_causes_here: BTreeMap<String, usize> = report
            .refused_causes
            .iter()
            .filter_map(|(cause, count)| {
                let before = before_causes.get(cause).copied().unwrap_or(0);
                let delta = count.saturating_sub(before);
                (delta > 0).then(|| (cause.clone(), delta))
            })
            .collect();
        witness_digests.push(hash.clone());
        manifest.sources.insert(
            input.key,
            DomainTrainedSource {
                path: input.path.display().to_string(),
                hash,
                kind: input.kind,
                extractor: DOMAIN_EXTRACTOR.to_string(),
                candidates: candidates_seen,
                promoted: promoted_here,
                quarantined: quarantined_here,
                refused: report.refused.saturating_sub(before_refused),
                refused_causes: refused_causes_here,
                auto_admitted: report
                    .auto_admitted
                    .saturating_sub(before_auto_admitted),
                auto_quarantined: report
                    .auto_quarantined
                    .saturating_sub(before_auto_quarantined),
                auto_retracted: report
                    .auto_retracted
                    .saturating_sub(before_auto_retracted),
                held_out_checked: report
                    .held_out_checked
                    .saturating_sub(before_held_out_checked),
                held_out_matched: report
                    .held_out_matched
                    .saturating_sub(before_held_out_matched),
            },
        );
        report.analyzed += 1;
    }
    if dirty || !dir.join(DOMAIN_FILE).exists() {
        model.normalize();
        let new_id = model.compute_id();
        model.model_id = new_id.clone();
        for plan in &mut model.plans {
            plan.model_id = new_id.clone();
        }
        if let Some(old) = &old_model {
            replay_domain_model(old, &model)?;
        }
        if old_id.as_deref() != Some(new_id.as_str()) {
            model.parent_id = old_id.clone();
        }
        model.verify()?;
        manifest.model_id = new_id.clone();
        report.promoted_ids.sort();
        report.promoted_ids.dedup();
        report.quarantined_ids.sort();
        report.quarantined_ids.dedup();
        witness_digests.sort();
        witness_digests.dedup();
        plan_ids.sort();
        plan_ids.dedup();
        manifest.last_receipt = Some(DomainReceipt {
            parent_id: model.parent_id.clone(),
            model_id: new_id,
            promoted: report.promoted_ids.clone(),
            quarantined: report.quarantined_ids.clone(),
            refused_causes: report.refused_causes.clone(),
            witness_digests,
            plans: plan_ids,
        });
        save_domain_model(dir, &model, &manifest)?;
    }
    report.model_id = model.model_id;
    report.parent_id = model.parent_id;
    report.domains_total = model.domains.len();
    Ok(report)
}

/// Collect the global library's readable text documents as domain sources.
/// Folder PDFs with fresh text mirrors are included; a missing mirror or a
/// non-text plain file is a named refusal, never silently skipped.
pub fn library_inputs() -> Result<Vec<TrainInput>, String> {
    learn::library_inputs()
}

pub fn scaffold_domain_inputs(root: &Path) -> Result<Vec<TrainInput>, String> {
    learn::directory_inputs(root, "dir", false)
}

fn expected_term(question: &str) -> Option<(String, bool)> {
    let lower = question.trim().to_ascii_lowercase();
    let quote = [
        "quote",
        "verbatim",
        "word-for-word",
        "word for word",
        "exact wording",
        "copy the definition",
    ]
    .iter()
    .any(|cue| lower.contains(cue));
    let term = question
        .trim()
        .trim_end_matches(['?', '.', '!'])
        .trim()
        .to_string();
    let term = if quote {
        let lower = term.to_ascii_lowercase();
        if let Some(at) = lower.find("definition of ") {
            term[at + "definition of ".len()..].to_string()
        } else if let Some(at) = lower.find("what is ") {
            term[at + "what is ".len()..].to_string()
        } else {
            term
        }
    } else {
        let lower = term.to_ascii_lowercase();
        let prefixes = [
            "what is ",
            "what are ",
            "define ",
            "explain ",
            "tell me about ",
            "describe ",
        ];
        let mut stripped = term.clone();
        for prefix in prefixes {
            if lower.starts_with(prefix) {
                stripped = term[prefix.len()..].to_string();
                break;
            }
        }
        stripped
    };
    let mut cleaned = strip_article(&term);
    for suffix in [
        " word-for-word",
        " word for word",
        " verbatim",
        " exactly",
        " please",
    ] {
        if cleaned.to_ascii_lowercase().ends_with(suffix) {
            let cut = cleaned.len() - suffix.len();
            cleaned = cleaned[..cut].trim().to_string();
        }
    }
    if cleaned.is_empty() {
        None
    } else {
        Some((cleaned, quote))
    }
}

/// Append a retraction receipt to the local domain model and re-pin its
/// version. The domain record remains for replay/audit; answers skip it.
pub fn retract_domain(dir: &Path, domain_id: &str, reason: &str) -> Result<DomainModel, String> {
    let mut model = load_domain_model(dir)?
        .ok_or_else(|| format!("no domain model at {}", domain_paths(dir).0.display()))?;
    let old_id = model.model_id.clone();
    model.retract(domain_id, reason)?;
    model.normalize();
    let new_id = model.compute_id();
    model.model_id = new_id.clone();
    model.parent_id = Some(old_id);
    for plan in &mut model.plans {
        plan.model_id = new_id.clone();
    }
    model.verify()?;
    let mut manifest = load_domain_manifest(dir)?.unwrap_or_default();
    manifest.model_id = new_id.clone();
    save_domain_model(dir, &model, &manifest)?;
    Ok(model)
}

fn auto_domain_from_source(
    model: &DomainModel,
    domain: &DomainRecord,
    source_key: &str,
) -> bool {
    domain
        .admission
        .as_ref()
        .and_then(|evidence_id| model.evidence.get(evidence_id))
        .is_some_and(|evidence| evidence.source == source_key)
}

fn find_domain<'a>(model: &'a DomainModel, term: &str) -> Option<&'a DomainRecord> {
    let wanted = normalize_id(term);
    model
        .domains
        .iter()
        .filter(|domain| {
            matches!(domain.scope, DomainScope::Shared) && !model.is_retracted(&domain.id)
        })
        .find(|domain| normalize_id(&domain.display) == wanted || domain.name == wanted)
}

fn render_definition(record: &DomainRecord, model_id: &str) -> String {
    let mut out = format!("{}\n", record.display);
    out.push_str(&format!("kind: {}\n", record.kind));
    let components: Vec<String> = record
        .relations
        .iter()
        .filter(|relation| relation.kind == "has_component")
        .map(|relation| {
            let kind = record
                .concepts
                .iter()
                .find(|concept| concept.name == relation.to)
                .map(|concept| concept.kind.as_str())
                .unwrap_or(relation.to.as_str());
            format!("{}: {}", relation.to, kind)
        })
        .collect();
    if !components.is_empty() {
        out.push_str("components:\n");
        for component in components {
            out.push_str(&format!("  {component}\n"));
        }
    }
    if !record.laws.is_empty() {
        out.push_str("laws:\n");
        for law in &record.laws {
            out.push_str(&format!("  {}\n", law.formula));
        }
    }
    out.push_str(&format!(
        "basis: model-derived (Inferred, model_id={model_id})\n"
    ));
    out.push_str("provenance: source digests only; no source text retained\n");
    out
}

pub fn answer_question(model: &DomainModel, question: &str) -> DomainAnswer {
    let Some((term, quote)) = expected_term(question) else {
        return DomainAnswer::Unmatched;
    };
    let Some(record) = find_domain(model, &term) else {
        return DomainAnswer::Unmatched;
    };
    if quote && record.licensed_quotes.is_empty() && model.licensed_quotes.is_empty() {
        return DomainAnswer::Refused {
            code: "no_licensed_source".to_string(),
            reason: format!(
                "no licensed source text is available for `{}`; the model stores canonical symbols, laws, and source digests only",
                record.display
            ),
            term: Some(record.display.clone()),
            model_id: model.model_id.clone(),
        };
    }
    let mut rows = vec![
        json!({"label": "definition", "detail": render_definition(record, &model.model_id).lines().collect::<Vec<_>>().join("; ")}),
    ];
    rows.push(json!({"label": "kind", "detail": record.kind}));
    for relation in record
        .relations
        .iter()
        .filter(|relation| relation.kind == "has_component")
    {
        let kind = record
            .concepts
            .iter()
            .find(|concept| concept.name == relation.to)
            .map(|concept| concept.kind.as_str())
            .unwrap_or(relation.to.as_str());
        rows.push(json!({"label": format!("component:{}", relation.to), "detail": kind}));
    }
    for law in &record.laws {
        rows.push(json!({"label": format!("law:{}", law.name), "detail": law.formula}));
    }
    let components: Vec<Value> = record
        .relations
        .iter()
        .filter(|relation| relation.kind == "has_component")
        .map(|relation| {
            let kind = record
                .concepts
                .iter()
                .find(|concept| concept.name == relation.to)
                .map(|concept| concept.kind.clone())
                .unwrap_or_else(|| relation.to.clone());
            json!({"role": relation.to, "kind": kind})
        })
        .collect();
    let laws: Vec<String> = record.laws.iter().map(|law| law.formula.clone()).collect();
    let relations: Vec<Value> = record
        .relations
        .iter()
        .map(|relation| json!({"kind": relation.kind, "from": relation.from, "to": relation.to}))
        .collect();
    let mut support = Vec::new();
    let mut seen = BTreeSet::new();
    for provenance in &record.provenance {
        let key = (
            provenance.source.clone(),
            provenance.source_hash.clone(),
            provenance.locator.clone(),
        );
        if seen.insert(key) {
            support.push(json!({
                "kind": "source_digest",
                "source": provenance.source,
                "digest": provenance.source_hash,
                "locator": provenance.locator,
            }));
        }
    }
    support.insert(
        0,
        json!({
            "kind": "model_record",
            "id": record.id,
            "expectation_id": record.expectation_id,
            "receipt_id": record.receipt_id,
        }),
    );
    let text = render_definition(record, &model.model_id);
    let json = json!({
        "status": "ok",
        "target": record.display,
        "source": {"kind": "model", "model_id": model.model_id, "domain_id": record.id},
        "reason_code": "model_derived",
        "reason": "",
        "next": [],
        "rows": rows,
        "model_id": model.model_id,
        "tier": DOMAIN_TIER_INFERRED,
        "basis": "model",
        "answer": {
            "term": record.display,
            "kind": record.kind,
            "components": components,
            "laws": laws,
            "relations": relations,
            "basis": "model-derived",
            "tier": DOMAIN_TIER_INFERRED,
            "model_id": model.model_id,
            "support": support,
        },
        "support": support,
    });
    DomainAnswer::Answered { json, text }
}

pub fn model_dir_for_cli() -> Result<PathBuf, String> {
    domain_dir()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rheo-domain-{tag}-{}-{}",
            std::process::id(),
            TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn train_text(dir: &Path, models: &Path, files: &[(&str, &str)]) -> DomainTrainReport {
        let mut inputs = Vec::new();
        for (name, text) in files {
            let path = dir.join(name);
            fs::write(&path, text).unwrap();
            inputs.push(TrainInput {
                key: format!("domain:{}", path.display()),
                path,
                kind: "domain".to_string(),
                content: Ok(text.to_string()),
            });
        }
        train_domains(models, inputs).unwrap()
    }

    #[test]
    fn domain_model_quarantines_without_expectation_and_verifies_tamper() {
        let dir = scratch("quarantine");
        let models = dir.join("models");
        let report = train_text(
            &dir,
            &models,
            &[(
                "group.md",
                "Group is an algebraic structure.\nGroup has a carrier that is a set.\nRule: closed(?x) :- kind(?x, algebraic_structure).\n",
            )],
        );
        assert_eq!(report.promoted, 0, "{report:?}");
        assert_eq!(report.quarantined, 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        assert!(model.domains.is_empty());
        let candidate = &model.candidates[0];
        assert_eq!(candidate.status, "quarantined");
        assert_eq!(candidate.cause.as_deref(), Some("no_expectation"));
        let (path, _) = domain_paths(&models);
        let mut tampered: Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        tampered["domains"] = json!([]);
        tampered["candidates"][0]["name"] = json!("tampered");
        fs::write(&path, serde_json::to_string_pretty(&tampered).unwrap()).unwrap();
        assert!(load_domain_model(&models).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn expectations_promote_clifford_candidate_and_replay_keeps_old_knowledge() {
        let dir = scratch("promote");
        let models = dir.join("models");
        let seed = "AlgebraicStructure requires a carrier that is a vector space.\nAlgebraicStructure requires a quadratic form.\n";
        let clifford = "Clifford algebra is an algebraic structure.\nClifford algebra has a carrier that is a vector space.\nClifford algebra has a quadratic form.\nRule: structured(?x) :- kind(?x, algebraic_structure), has_component(?x, ?c).\nproduct(v, v) = q(v)\nClifford algebra is defined as the algebra generated by a vector space with a quadratic form.\n";
        let report = train_text(
            &dir,
            &models,
            &[("seed.md", seed), ("clifford.md", clifford)],
        );
        assert_eq!(report.promoted, 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        assert_eq!(model.domains.len(), 1);
        assert_eq!(model.plans.len(), 2);
        assert_eq!(
            model
                .expectations
                .iter()
                .filter(|e| e.satisfied_by.is_some())
                .count(),
            2
        );
        assert!(
            !fs::read_to_string(domain_paths(&models).0)
                .unwrap()
                .contains("generated by a vector space")
        );
        let answer = model.answer_question("what is Clifford algebra?");
        let DomainAnswer::Answered { json, text } = answer else {
            panic!("expected answer: {answer:?}");
        };
        assert_eq!(json["tier"], "Inferred");
        assert_eq!(json["basis"], "model");
        assert_eq!(json["answer"]["term"], "Clifford algebra");
        assert!(
            json["answer"]["laws"]
                .as_array()
                .unwrap()
                .iter()
                .any(|law| law
                    .as_str()
                    .is_some_and(|f| f.contains("product(v, v) = q(v)")))
        );
        assert!(text.contains("model-derived"));
        let quote = model.answer_question("quote the definition of Clifford algebra word-for-word");
        assert!(
            matches!(quote, DomainAnswer::Refused { code, .. } if code == "no_licensed_source")
        );
        let old_id = model.model_id.clone();
        let second = train_text(
            &dir,
            &models,
            &[(
                "later.md",
                "Other thing is a mathematical structure.\nOther thing has a carrier that is a vector space.\n",
            )],
        );
        assert_eq!(second.promoted, 0, "{second:?}");
        let after = load_domain_model(&models).unwrap().unwrap();
        assert_eq!(after.domains.len(), 1);
        assert!(
            after
                .domains
                .iter()
                .any(|domain| domain.id == model.domains[0].id)
        );
        assert_ne!(after.model_id, old_id);
        let DomainAnswer::Answered { json, .. } =
            after.answer_question("what is Clifford algebra?")
        else {
            panic!("old answer lost");
        };
        assert_eq!(json["model_id"], after.model_id);
        let mut dropped = after.clone();
        dropped.domains.clear();
        dropped.model_id = dropped.compute_id();
        assert!(replay_domain_model(&after, &dropped).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracted_identifiers_are_sanitized_and_prose_equations_are_ignored() {
        let dir = scratch("sanitize");
        let models = dir.join("models");
        let report = train_text(
            &dir,
            &models,
            &[(
                "notes.md",
                "20 gallon tank is a container.\n20 gallon tank has a body that is a container.\nRule: valid(?x) :- kind(?x, container).\nThe equation F(r) = k e where the function applies.\n",
            )],
        );
        assert_eq!(report.analyzed, 1, "{report:?}");
        assert_eq!(report.refused, 0, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        let candidate = &model.candidates[0];
        assert_eq!(candidate.status, "quarantined");
        assert_eq!(candidate.cause.as_deref(), Some("no_expectation"));
        assert!(candidate.name.starts_with("n_20_"), "{}", candidate.name);
        assert!(candidate.pack_hash.is_some());
        assert!(candidate.laws.iter().all(|law| !law.formula.contains("where")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn conditional_form_alone_does_not_promote_a_domain() {
        let dir = scratch("form-conditional");
        let models = dir.join("models");
        let prose = "Sky is an atmospheric phenomenon.\nIf the sky is dark, then the sky is wet.\nThe sky is dark.\nFor example, if the sky is blue, then the sky is warm.\n";
        let input = || TrainInput {
            key: "library:prose.md".to_string(),
            path: dir.join("prose.md"),
            kind: "library".to_string(),
            content: Ok(prose.to_string()),
        };
        crate::model::train_inputs(&models, vec![input()]).unwrap();
        let shape_model = crate::model::load(&models).unwrap().unwrap();
        assert!(
            shape_model
                .shapes
                .iter()
                .any(|shape| shape.scheme == "conditional"),
            "{:?}",
            shape_model.shapes.iter().map(|shape| &shape.scheme).collect::<Vec<_>>()
        );
        let report = train_domains(&models, vec![input()]).unwrap();
        assert_eq!(report.promoted, 0, "{report:?}");
        assert_eq!(report.quarantined, 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        assert!(model.domains.is_empty());
        assert!(model.expectations.iter().all(|expectation| {
            expectation.kind != "conditional_rule"
        }));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn natural_conditionals_extract_canonical_rules_and_promote_with_proof() {
        let dir = scratch("prose-rule");
        let models = dir.join("models");
        let seed = "AtmosphericPhenomenon requires a sky that is wet.\n";
        let prose = "Sky is an atmospheric phenomenon.\nIf the sky is dark, then the sky is wet.\nThe sky is dark.\nFor example, if the sky is blue, then the sky is warm.\n";
        let report = train_text(
            &dir,
            &models,
            &[("seed.md", seed), ("prose.md", prose)],
        );
        assert_eq!(report.promoted, 1, "{report:?}");
        assert_eq!(report.refused, 0, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        let domain = &model.domains[0];
        assert_eq!(domain.name, "sky");
        assert!(domain.laws.iter().any(|law| {
            law.kind == "rule"
                && law.formula == "classified_as(sky, wet) :- classified_as(sky, dark)"
        }));
        assert!(domain
            .facts
            .iter()
            .any(|fact| fact.pred == "classified_as" && fact.args == ["sky", "dark"]));
        let pack = DomainPack::parse(&domain.pack_text).unwrap();
        assert!(pack.derives("classified_as", &["sky", "wet"]));
        assert!(!domain
            .laws
            .iter()
            .any(|law| law.formula.contains("warm")));
        let model_text = fs::read_to_string(domain_paths(&models).0).unwrap();
        assert!(!model_text.contains("If the sky is dark"), "{model_text}");
        assert!(!model_text.contains("The sky is dark"), "{model_text}");

        // Compound or non-copula conditionals refuse rather than guessing.
        let compound_models = dir.join("models-compound");
        let compound = train_text(
            &dir,
            &compound_models,
            &[(
                "compound.md",
                "If the sky is dark and the ground is wet, then the game is lost.\n",
            )],
        );
        assert_eq!(compound.promoted, 0, "{compound:?}");
        assert!(compound.refused >= 1, "{compound:?}");
        let compound_model = load_domain_model(&compound_models).unwrap();
        if let Some(compound_model) = compound_model {
            assert!(compound_model.domains.is_empty());
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unanchored_examples_and_generic_heads_do_not_promote() {
        let dir = scratch("unanchored");
        let models = dir.join("models");
        let seed = "EyeDoctor requires a jean that is in france.\n";
        let example = "Priya is an eye doctor.\nIf Jean is in Paris, then Jean is in France.\nJean is in Paris.\n";
        let report = train_text(
            &dir,
            &models,
            &[("seed.md", seed), ("example.md", example)],
        );
        assert_eq!(report.promoted, 0, "{report:?}");
        assert!(report.refused >= 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        assert!(model.domains.is_empty());
        assert!(model.expectations.iter().all(|expectation| expectation.satisfied_by.is_none()));

        let generic = "String type is a great example.\nIf the sky is dark, then the sky is wet.\nThe sky is dark.\n";
        let generic_report = train_text(
            &dir,
            &models,
            &[("generic.md", generic)],
        );
        assert_eq!(generic_report.promoted, 0, "{generic_report:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prose_only_books_quarantine_as_lexicons_not_active_domains() {
        let dir = scratch("lexicon");
        let models = dir.join("models");
        let report = train_text(
            &dir,
            &models,
            &[(
                "group.md",
                "Group is an algebraic structure.\nGroup has a carrier that is a set.\n",
            )],
        );
        assert_eq!(report.promoted, 0, "{report:?}");
        assert_eq!(report.quarantined, 1, "{report:?}");
        assert_eq!(report.refused, 0, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        assert!(model.domains.is_empty());
        let candidate = &model.candidates[0];
        assert_eq!(candidate.status, "quarantined");
        assert_eq!(candidate.cause.as_deref(), Some("no_laws"));
        assert!(candidate.pack_text.is_some());
        assert!(candidate.laws.is_empty());
        assert!(candidate.concepts.iter().any(|concept| concept.name == "carrier"));
        assert!(matches!(
            model.answer_question("what is Group?"),
            DomainAnswer::Unmatched
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn form_sections_guide_extraction_and_shape_links_verify() {
        let dir = scratch("guided");
        let models = dir.join("models");
        let seed = "AlgebraicStructure requires a carrier that is a vector space.\nAlgebraicStructure requires a quadratic form.\n";
        let clifford = "Clifford algebra is an algebraic structure.\nClifford algebra has a carrier that is a vector space.\nClifford algebra has a quadratic form.\nRule: structured(?x) :- kind(?x, algebraic_structure), has_component(?x, ?c).\nproduct(v, v) = q(v)\n";
        let state = "GameState is a state.\nRule: valid(?x) :- kind(?x, state).\n";
        let loop_code = "pub fn run_game(state: &mut GameState, input: &mut ControllerInput, renderer: &mut FrameRenderer) {\n    loop {\n        input.poll();\n        resolve_logic(state);\n        renderer.render(state);\n    }\n}\n";
        let input = |key: &str, kind: &str, text: &str| TrainInput {
            key: key.to_string(),
            path: dir.join(key.replace(':', "_")),
            kind: kind.to_string(),
            content: Ok(text.to_string()),
        };
        let shape_inputs = vec![
            input("library:clifford.md", "library", clifford),
            input("library:state.md", "library", state),
            input("library:seed.md", "library", seed),
            input("dir:loop.rs", "code", loop_code),
        ];
        crate::model::train_inputs(&models, shape_inputs).unwrap();
        let shape_model = crate::model::load(&models).unwrap().unwrap();
        assert!(
            shape_model
                .shapes
                .iter()
                .any(|shape| shape.scheme == "construction"),
            "{:?}",
            shape_model.shapes.iter().map(|shape| &shape.scheme).collect::<Vec<_>>()
        );
        let domain_inputs = vec![
            input("library:seed.md", "library", seed),
            input("library:clifford.md", "library", clifford),
            input("library:state.md", "library", state),
        ];
        let report = train_domains(&models, domain_inputs).unwrap();
        assert_eq!(report.promoted, 2, "{report:?}");
        assert_eq!(report.guided_sources, 2, "{report:?}");
        assert!(report.guided_sections >= 2, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        assert_eq!(model.links.len(), 1, "{:?}", model.links);
        model.verify_links(Some(&shape_model)).unwrap();
        assert!(model.verify_links(None).is_err());
        assert!(model.expectations.iter().any(|expectation| {
            expectation.origin.starts_with("shape:")
                && expectation.origin_model_id.as_deref() == Some(shape_model.model_id.as_str())
                && expectation.satisfied_by.is_some()
        }));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn movie_text_is_refused_and_unlicensed_quotes_are_refused() {
        let dir = scratch("refusals");
        let models = dir.join("models");
        let report = train_text(
            &dir,
            &models,
            &[
                (
                    "movie.md",
                    "In this movie the characters discuss a clifford algebra and its plot.\n",
                ),
                (
                    "quoted.md",
                    "Quote: A domain is a set of elements.\nGroup is an algebraic structure.\nGroup has a carrier that is a set.\nRule: closed(?x) :- kind(?x, algebraic_structure).\n",
                ),
            ],
        );
        assert!(
            report
                .refused_causes
                .get("description_only")
                .copied()
                .unwrap_or(0)
                >= 1
                || report.refused_causes.get("no_laws").copied().unwrap_or(0) >= 1,
            "{report:?}"
        );
        assert_eq!(
            report.refused_causes.get("unlicensed_source"),
            Some(&1),
            "{report:?}"
        );
        let model = load_domain_model(&models).unwrap().unwrap();
        assert!(model.domains.is_empty());
        assert!(
            model
                .candidates
                .iter()
                .all(|candidate| candidate.status != "promoted")
        );
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn core_pack_expectations_bootstrap_an_anchored_clifford_domain_without_seed() {
        let dir = scratch("core-pack");
        let models = dir.join("models");
        let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../domains/core.rhl");
        let prose = "Clifford algebra is an algebraic structure.\nClifford algebra has a carrier that is a vector space.\nClifford algebra has a quadratic form.\nRule: structured(?x) :- kind(?x, algebraic_structure), has_component(?x, ?c).\nproduct(v, v) = q(v)\n";
        let path = dir.join("clifford.md");
        fs::write(&path, prose).unwrap();
        let report = train_domains_with_core(
            &models,
            vec![TrainInput {
                key: "library:clifford.md".to_string(),
                path,
                kind: "library".to_string(),
                content: Ok(prose.to_string()),
            }],
            Some(&core),
        )
        .unwrap();
        assert_eq!(report.core_expectations, 8, "{report:?}");
        assert_eq!(report.promoted, 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        assert_eq!(model.domains.len(), 1);
        assert_eq!(model.domains[0].name, "clifford_algebra");
        assert!(model
            .expectations
            .iter()
            .any(|expectation| expectation.origin == "core:domain-core"
                && expectation.satisfied_by.is_some()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn blessed_catalog_branches_fill_core_expectations_and_derive_held_out_proofs() {
        let dir = scratch("blessed");
        let models = dir.join("models");
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../domains");
        let core = base.join("core.rhl");
        let catalog = base.join("catalog.json");
        let report = train_domains_with_seeds(&models, Vec::new(), Some(&core), Some(&catalog))
            .unwrap();
        assert_eq!(report.core_expectations, 8, "{report:?}");
        assert_eq!(report.blessed_packs, 7, "{report:?}");
        assert_eq!(report.promoted, 7, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        let names: Vec<_> = model.domains.iter().map(|domain| domain.name.as_str()).collect();
        for expected in [
            "formal_logic",
            "mathematics",
            "calculus",
            "clifford_algebra",
            "common_law",
            "constitutional_law",
            "wgsl",
        ] {
            assert!(names.contains(&expected), "{expected} missing from {names:?}");
        }
        let formal = model
            .domains
            .iter()
            .find(|domain| domain.name == "formal_logic")
            .expect("formal logic branch");
        let pack = DomainPack::parse(&formal.pack_text).unwrap();
        assert!(pack.derives("valid", &["argument_sample"]));
        assert!(pack.derives("sound", &["argument_sample"]));
        let mathematics = model
            .domains
            .iter()
            .find(|domain| domain.name == "mathematics")
            .expect("mathematics branch");
        let math_pack = DomainPack::parse(&mathematics.pack_text).unwrap();
        assert!(math_pack.derives("uses", &["mathematics", "algebra"]));
        let clifford = model
            .domains
            .iter()
            .find(|domain| domain.name == "clifford_algebra")
            .expect("clifford branch");
        let clifford_pack = DomainPack::parse(&clifford.pack_text).unwrap();
        assert!(clifford_pack.derives("square_law", &["v"]));
        let calculus = model
            .domains
            .iter()
            .find(|domain| domain.name == "calculus")
            .expect("calculus branch");
        let calculus_pack = DomainPack::parse(&calculus.pack_text).unwrap();
        assert!(calculus_pack.derives("continuous", &["sample_function"]));
        assert!(calculus_pack.derives("has_limit", &["sample_function"]));
        assert!(calculus_pack.derives(
            "integrable_on_closed_interval",
            &["sample_function"]
        ));
        assert!(calculus_pack.derives("uses", &["calculus", "derivative"]));
        let common_law = model
            .domains
            .iter()
            .find(|domain| domain.name == "common_law")
            .expect("common law branch");
        let common_law_pack = DomainPack::parse(&common_law.pack_text).unwrap();
        assert!(common_law_pack.derives("precedent_based", &["common_law"]));
        assert!(common_law_pack.derives("uses", &["common_law", "precedent"]));
        let constitutional = model
            .domains
            .iter()
            .find(|domain| domain.name == "constitutional_law")
            .expect("constitutional law branch");
        let constitutional_pack = DomainPack::parse(&constitutional.pack_text).unwrap();
        assert!(constitutional_pack.derives("has_power", &["legislature", "legislative_power"]));
        assert!(constitutional_pack.derives("separated", &["sample_constitution"]));
        assert!(constitutional_pack.derives(
            "uses",
            &["constitutional_law", "written_constitution"]
        ));
        let wgsl = model
            .domains
            .iter()
            .find(|domain| domain.name == "wgsl")
            .expect("wgsl branch");
        let wgsl_pack = DomainPack::parse(&wgsl.pack_text).unwrap();
        assert!(wgsl_pack.derives("entry_point", &["vertex_main"]));
        assert!(wgsl_pack.derives("shader_function", &["fragment_main"]));
        assert!(wgsl_pack.derives("type_resolves", &["literal_one", "i32"]));
        assert!(wgsl_pack.derives("uses", &["wgsl", "type"]));
        assert!(model
            .expectations
            .iter()
            .filter(|expectation| expectation.origin == "core:domain-core")
            .all(|expectation| expectation.satisfied_by.is_some()));
        // Branch expectations come from parent packs, never self-approval.
        assert!(model
            .expectations
            .iter()
            .filter(|expectation| expectation.origin == "blessed:mathematics")
            .all(|expectation| expectation
                .satisfied_by
                .as_deref()
                .is_some_and(|id| model
                    .domains
                    .iter()
                    .any(|domain| domain.id == id && domain.name == "calculus"))));
        // Catalog metadata is mandatory.
        let bad = dir.join("bad-catalog.json");
        fs::write(
            &bad,
            r#"{"version":1,"blessed":[{"id":"bad","kind":"branch","pack":"missing.rhl","license":"","curator":"","source":"","parent":"core"}]}"#,
        )
        .unwrap();
        assert!(blessed_catalog_inputs(&bad).is_err());
        // A declared held-out proof that the pack cannot derive refuses.
        let failed_proof = dir.join("failed-proof.json");
        let mut catalog_json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&catalog).unwrap()).unwrap();
        catalog_json["blessed"][1]["pack"] = serde_json::json!(base
            .join("formal-logic.rhl")
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .to_string());
        catalog_json["blessed"][1]["held_out"] =
            serde_json::json!([{"pred": "valid", "args": ["missing_argument"]}]);
        fs::write(&failed_proof, catalog_json.to_string()).unwrap();
        let error = blessed_catalog_inputs(&failed_proof).unwrap_err();
        assert!(error.contains("held-out proof"), "{error}");
        // Library-derived branches need attribution metadata.
        let missing_url = dir.join("missing-url.json");
        let mut catalog_json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&catalog).unwrap()).unwrap();
        catalog_json["blessed"][1]["source_url"] = serde_json::json!("");
        fs::write(&missing_url, catalog_json.to_string()).unwrap();
        let error = blessed_catalog_inputs(&missing_url).unwrap_err();
        assert!(error.contains("source_url"), "{error}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_blessed_pack_cannot_self_satisfy_its_own_expectation() {
        let dir = scratch("self-expectation");
        let models = dir.join("models");
        let pack_body = "sort entity.\npred is_a(entity, entity).\npred specializes(entity, entity).\npred requires(entity, entity).\npred uses(entity, entity).\npred has_component(entity, entity).\npred part_of(entity, entity).\npred defines(entity, entity).\npred proves(entity, entity).\npred derives(entity, entity).\npred expects(entity, entity, entity).\npred kind(entity, entity).\nfact @src(\"self:v1\") kind(fake_system, structure).\nfact @src(\"self:v1\") kind(gadget, widget).\nfact @src(\"self:v1\") expects(fake_system, gadget, widget).\nfact @src(\"self:v1\") has_component(fake_system, gadget).\nrule @src(\"self:v1\") uses(fake_system, gadget) :- has_component(fake_system, gadget).";
        let hash = {
            let mut h = 0xcbf29ce484222325u64;
            for b in pack_body.as_bytes() {
                h ^= *b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
            h
        };
        let pack = format!("# domain-pack fake-system\n# hash {hash:016x}\n{pack_body}\n");
        let pack_path = dir.join("fake.rhl");
        fs::write(&pack_path, pack).unwrap();
        let catalog = dir.join("catalog.json");
        let pack_file = pack_path.display().to_string();
        fs::write(
            &catalog,
            serde_json::json!({
                "version": 1,
                "blessed": [
                    {
                        "id": "core",
                        "kind": "core",
                        "pack": pack_file,
                        "license": "MIT",
                        "curator": "t",
                        "source": "authored:x",
                        "parent": null
                    },
                    {
                        "id": "fake-system",
                        "kind": "branch",
                        "pack": pack_file,
                        "license": "MIT",
                        "curator": "t",
                        "source": "authored:x",
                        "parent": "core",
                        "held_out": [{"pred": "uses", "args": ["fake_system", "gadget"]}]
                    }
                ]
            })
            .to_string(),
        )
        .unwrap();
        let report =
            train_domains_with_seeds(&models, Vec::new(), None, Some(&catalog)).unwrap();
        assert_eq!(report.promoted, 0, "{report:?}");
        assert_eq!(report.quarantined, 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        assert!(model.domains.is_empty());
        assert_eq!(model.expectations.len(), 1);
        assert!(model.expectations[0].satisfied_by.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn model_verify_rejects_generic_or_unanchored_stored_domains() {
        let dir = scratch("verify-domain");
        let models = dir.join("models");
        let seed = "AtmosphericPhenomenon requires a sky that is wet.\n";
        let prose = "Sky is an atmospheric phenomenon.\nIf the sky is dark, then the sky is wet.\nThe sky is dark.\nFor example, if the sky is blue, then the sky is warm.\n";
        train_text(&dir, &models, &[("seed.md", seed), ("prose.md", prose)]);
        let model = load_domain_model(&models).unwrap().unwrap();
        let mut generic = model.clone();
        generic.domains[0].kind = "entity".to_string();
        generic.domains[0].id = generic.domains[0].compute_id();
        generic.model_id = generic.compute_id();
        for plan in &mut generic.plans {
            plan.model_id = generic.model_id.clone();
        }
        assert!(generic.verify().unwrap_err().contains("untyped head"));
        let mut unanchored = model.clone();
        unanchored.domains[0].laws = vec![DomainLaw {
            name: "classified_as_rule".to_string(),
            formula: "classified_as(ground, wet) :- classified_as(jean, in_pari)".to_string(),
            kind: "rule".to_string(),
        }];
        unanchored.domains[0].id = unanchored.domains[0].compute_id();
        unanchored.model_id = unanchored.compute_id();
        for plan in &mut unanchored.plans {
            plan.model_id = unanchored.model_id.clone();
        }
        assert!(unanchored.verify().unwrap_err().contains("no anchored law"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn retraction_demotes_an_active_domain_without_dropping_history() {
        let dir = scratch("retract");
        let models = dir.join("models");
        let seed = "AtmosphericPhenomenon requires a sky that is wet.\n";
        let prose = "Sky is an atmospheric phenomenon.\nIf the sky is dark, then the sky is wet.\nThe sky is dark.\nFor example, if the sky is blue, then the sky is warm.\n";
        let report = train_text(&dir, &models, &[("seed.md", seed), ("prose.md", prose)]);
        assert_eq!(report.promoted, 1, "{report:?}");
        let before = load_domain_model(&models).unwrap().unwrap();
        let domain_id = before.domains[0].id.clone();
        assert!(matches!(
            before.answer_question("what is sky?"),
            DomainAnswer::Answered { .. }
        ));
        let after = retract_domain(&models, &domain_id, "false positive").unwrap();
        assert_eq!(after.domains.len(), 1);
        assert_eq!(after.retracted.len(), 1);
        assert_eq!(after.parent_id.as_deref(), Some(before.model_id.as_str()));
        assert!(after.is_retracted(&domain_id));
        after.verify().unwrap();
        assert!(matches!(
            after.answer_question("what is sky?"),
            DomainAnswer::Unmatched
        ));
        assert!(retract_domain(&models, &domain_id, "again").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

}
