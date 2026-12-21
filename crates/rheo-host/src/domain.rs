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
use rheo_reason::domain_pack::DomainPack;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const DOMAIN_FILE: &str = "domain-model.rheom";
pub const DOMAIN_MANIFEST_FILE: &str = "domain-model.manifest.json";
pub const DOMAIN_MANIFEST_VERSION: u32 = 1;
pub const DOMAIN_SEMANTICS: &str = "rheo-domain-model/v1";
pub const DOMAIN_EXTRACTOR: &str = "domain-extractor/v34";
pub const DOMAIN_TIER_INFERRED: &str = plugin_api::Tier::Inferred.title();
pub const DOMAIN_TIER_DECLARED: &str = plugin_api::Tier::Declared.title();

mod answer;
mod compile;
mod store;

pub use answer::DomainAnswer;
pub use answer::answer_question;
use compile::{build_domain_pack, build_lexicon_pack, generic_domain_kind, law_is_anchored};
use store::domain_dir;
pub use store::{
    DomainManifest, DomainReceipt, DomainTrainReport, DomainTrainedSource, domain_paths,
    load_domain_manifest, load_domain_model, save_domain_model,
};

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

impl DomainLaw {
    /// Explicit abstraction boundary of this law. A law only ranges over its
    /// anchored domain's declared concept vocabulary and pack.
    pub fn scope_label(&self) -> String {
        format!(
            "law `{}` ({}) over its anchored domain concept vocabulary and pack",
            self.name, self.kind
        )
    }

    /// The witness that would revise or retract this law.
    pub fn falsifier(&self) -> String {
        format!(
            "a cited source span, failed replay or counterexample contradicting `{}` revises law `{}`",
            self.formula, self.name
        )
    }
}

/// A limited-mirror report for a domain model: every law's scope and revision
/// trigger plus what the model omits (retracted and quarantined insights).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DomainMirrorReport {
    pub active_domains: Vec<String>,
    pub laws: Vec<DomainLawMirror>,
    pub omissions: Vec<String>,
    pub revision_triggers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DomainLawMirror {
    pub domain: String,
    pub law: String,
    pub scope: String,
    pub falsifier: String,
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
    Public,
    Scoped { label: String },
    Session { party: String },
}

impl DomainScope {
    pub fn is_session(&self) -> bool {
        matches!(self, Self::Session { .. })
    }

    pub fn to_privacy_scope(&self) -> crate::privacy::Scope {
        match self {
            Self::Shared => crate::privacy::Scope::Shared,
            Self::Public => crate::privacy::Scope::Public,
            Self::Scoped { .. } => crate::privacy::Scope::Shared,
            Self::Session { party } => crate::privacy::Scope::Session {
                party: party.clone(),
            },
        }
    }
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

/// One scored schema projection over a source document: the structural and
/// vocabulary evidence that put a schema in contention, with the exact cues.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SchemaProjection {
    pub schema: String,
    pub score: u32,
    #[serde(default)]
    pub components: BTreeMap<String, u32>,
    #[serde(default)]
    pub cues: Vec<String>,
}

/// Automated admission receipt for a structured library domain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdmissionEvidence {
    pub schema: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schema_projections: Vec<SchemaProjection>,
    pub source: String,
    pub source_hash: String,
    pub normative_blocks: usize,
    pub sections: usize,
    pub relations: usize,
    pub rules: usize,
    pub signatures: usize,
    pub recipes: usize,
    #[serde(default)]
    pub claims: usize,
    #[serde(default)]
    pub references: usize,
    pub units_total: usize,
    pub replay_checked: usize,
    pub replay_matched: usize,
    pub held_out_blocks: usize,
    pub held_out_matched: usize,
    #[serde(default)]
    pub held_out_precision_bps: u32,
    #[serde(default)]
    pub held_out_recall_bps: u32,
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
        self.schema_projections.sort_by(|left, right| {
            right
                .score
                .cmp(&left.score)
                .then_with(|| left.schema.cmp(&right.schema))
        });
        for projection in &mut self.schema_projections {
            projection.cues.sort();
            projection.cues.dedup();
        }
    }

    pub fn compute_id(&self) -> String {
        let mut payload = json!({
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
        });
        if !self.schema_projections.is_empty() {
            payload["schema_projections"] = json!(self.schema_projections);
        }
        if self.held_out_precision_bps > 0 || self.held_out_recall_bps > 0 {
            payload["held_out_precision_bps"] = json!(self.held_out_precision_bps);
            payload["held_out_recall_bps"] = json!(self.held_out_recall_bps);
        }
        if self.claims > 0 {
            payload["claims"] = json!(self.claims);
        }
        if self.references > 0 {
            payload["references"] = json!(self.references);
        }
        format!("evidence_{}", short_digest(&canonical_json(&payload)))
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

/// A scoped, source-attested contribution from one book to another domain.
/// Contribution rows never enter the target DomainPack as universal facts or
/// rules; they are typed links in the model graph.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Contribution {
    pub id: String,
    pub source: String,
    pub source_hash: String,
    pub target_domain: String,
    pub relation: String,
    pub term: String,
    pub kind: String,
    pub scope: String,
    pub tier: String,
    pub locator: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub witness: Option<String>,
}

impl Contribution {
    pub fn compute_id(&self) -> String {
        let mut payload = json!({
            "source": self.source,
            "source_hash": self.source_hash,
            "target_domain": self.target_domain,
            "relation": self.relation,
            "term": self.term,
            "kind": self.kind,
            "scope": self.scope,
            "tier": self.tier,
            "locator": self.locator,
        });
        if let Some(evidence) = &self.evidence {
            payload["evidence"] = json!(evidence);
        }
        if let Some(witness) = &self.witness {
            payload["witness"] = json!(witness);
        }
        format!("contribution_{}", short_digest(&canonical_json(&payload)))
    }

    pub fn seal(mut self) -> Self {
        self.id = self.compute_id();
        self
    }
}

/// One canonical term shared across active domains/books. Identity is the
/// canonical name; aliases collect observed spelling variants, and `kinds`
/// retains every kind/domain witness so kind conflicts are explicit.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CanonicalTerm {
    pub id: String,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub support: usize,
    #[serde(default)]
    pub kinds: BTreeMap<String, Vec<String>>,
}

fn canonical_term_id(name: &str) -> String {
    format!(
        "term_{}",
        short_digest(&canonical_json(&json!({"name": name})))
    )
}

fn singular_term_alias(name: &str) -> Option<String> {
    if let Some(base) = name.strip_suffix("ies")
        && base.len() >= 2
    {
        return Some(format!("{base}y"));
    }
    if name.len() >= 4
        && name.ends_with('s')
        && !name.ends_with("ss")
        && !name.ends_with("us")
        && !name.ends_with("is")
        && !name.ends_with("ics")
    {
        return Some(name[..name.len() - 1].to_string());
    }
    None
}

fn build_term_ledger(domains: &[DomainRecord], retracted: &[Retraction]) -> Vec<CanonicalTerm> {
    let retracted_ids: BTreeSet<&str> = retracted
        .iter()
        .map(|retraction| retraction.domain_id.as_str())
        .collect();
    let active: Vec<&DomainRecord> = domains
        .iter()
        .filter(|domain| !retracted_ids.contains(domain.id.as_str()))
        .collect();
    let mut observed: BTreeSet<String> = BTreeSet::new();
    for domain in &active {
        for concept in &domain.concepts {
            observed.insert(concept.name.clone());
        }
    }
    type TermBucket = (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>);
    let mut grouped: BTreeMap<String, BTreeMap<String, TermBucket>> = BTreeMap::new();
    for domain in &active {
        let sources: BTreeSet<String> = domain
            .provenance
            .iter()
            .map(|provenance| provenance.source.clone())
            .filter(|source| !source.is_empty())
            .collect();
        for concept in &domain.concepts {
            let canonical = singular_term_alias(&concept.name)
                .filter(|singular| observed.contains(singular))
                .unwrap_or_else(|| concept.name.clone());
            let entry = grouped
                .entry(canonical.clone())
                .or_default()
                .entry(concept.kind.clone())
                .or_default();
            entry.0.insert(concept.name.clone());
            entry.0.insert(canonical);
            entry.1.insert(domain.id.clone());
            entry.2.extend(sources.iter().cloned());
        }
    }
    let mut terms = Vec::new();
    for (name, by_kind) in grouped {
        let mut aliases: BTreeSet<String> = BTreeSet::new();
        let mut domains_set: BTreeSet<String> = BTreeSet::new();
        let mut sources_set: BTreeSet<String> = BTreeSet::new();
        let mut kinds: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (kind, (names, domain_ids, sources)) in by_kind {
            aliases.extend(names);
            domains_set.extend(domain_ids.iter().cloned());
            sources_set.extend(sources.iter().cloned());
            let mut ids: Vec<String> = domain_ids.into_iter().collect();
            ids.sort();
            kinds.insert(kind, ids);
        }
        aliases.remove(&name);
        let kind = if kinds.len() == 1 {
            kinds.keys().next().cloned().unwrap_or_default()
        } else {
            "conflict".to_string()
        };
        let support = sources_set.len();
        terms.push(CanonicalTerm {
            id: canonical_term_id(&name),
            name,
            kind,
            aliases: aliases.into_iter().collect(),
            domains: domains_set.into_iter().collect(),
            sources: sources_set.into_iter().collect(),
            support,
            kinds,
        });
    }
    terms.sort();
    terms
}

/// One exact source span for a canonical claim/rule fingerprint.
/// A domain claim span is the shared provenance span; one shape across
/// prose, code, and knowledge records.
pub type ClaimSpan = plugin_api::Span;

/// One canonical explicit claim, rule, or equation shared across active
/// domains. Identity is `(kind, normalized template, slot names)`; support is
/// the number of distinct sources carrying a matching span.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ClaimFingerprint {
    pub id: String,
    pub kind: String,
    pub template: String,
    #[serde(default)]
    pub slots: Vec<String>,
    pub support: usize,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub spans: Vec<ClaimSpan>,
}

/// A named conflict or consistency receipt. Receipts never overwrite active
/// rows: they name the conflicting witnesses, their spans, and the action
/// taken (`record` for scoped polysemy/review, `refuse`/`quarantine` for a
/// blocked candidate).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ConflictReceipt {
    pub id: String,
    pub kind: String,
    pub subject: String,
    pub witness: String,
    pub action: String,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub candidates: Vec<String>,
    #[serde(default)]
    pub spans: Vec<ClaimSpan>,
}

fn conflict_receipt_id(
    kind: &str,
    subject: &str,
    witness: &str,
    action: &str,
    domains: &[String],
    candidates: &[String],
    spans: &[ClaimSpan],
) -> String {
    format!(
        "conflict_{}",
        short_digest(&canonical_json(&json!({
            "kind": kind,
            "subject": subject,
            "witness": witness,
            "action": action,
            "domains": domains,
            "candidates": candidates,
            "spans": spans,
        })))
    )
}

fn claim_fingerprint_id(kind: &str, template: &str, slots: &[String]) -> String {
    format!(
        "fingerprint_{}",
        short_digest(&canonical_json(&json!({
            "kind": kind,
            "template": template,
            "slots": slots,
        })))
    )
}

fn lex_formula(formula: &str) -> Vec<String> {
    const TWO_CHAR: &[&str] = &[":-", "->", "<-", ">=", "<=", "!=", "==", "&&", "||"];
    let chars: Vec<char> = formula.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        if ch.is_whitespace() {
            at += 1;
            continue;
        }
        if at + 1 < chars.len() {
            let pair: String = chars[at..at + 2].iter().collect();
            if TWO_CHAR.contains(&pair.as_str()) {
                tokens.push(pair);
                at += 2;
                continue;
            }
        }
        if ch == '?' {
            let start = at;
            at += 1;
            while at < chars.len() && (chars[at].is_ascii_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            let token: String = chars[start..at].iter().collect();
            tokens.push(token.to_ascii_lowercase());
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = at;
            at += 1;
            while at < chars.len() && (chars[at].is_ascii_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            let token: String = chars[start..at].iter().collect();
            tokens.push(token.to_ascii_lowercase());
            continue;
        }
        if ch.is_ascii_digit() {
            let start = at;
            at += 1;
            while at < chars.len() && (chars[at].is_ascii_digit() || chars[at] == '.') {
                at += 1;
            }
            let token: String = chars[start..at].iter().collect();
            tokens.push(token);
            continue;
        }
        tokens.push(ch.to_string());
        at += 1;
    }
    tokens
}

fn canonical_var(index: usize) -> String {
    match index {
        0 => "?x".to_string(),
        1 => "?y".to_string(),
        2 => "?z".to_string(),
        other => format!("?v{other}"),
    }
}

/// Normalize a rule/equation formula: lowercase tokens, canonical whitespace,
/// and variables renamed in first-appearance order (`?x`, `?y`, `?z`, ...).
fn normalize_claim_formula(formula: &str) -> (String, Vec<String>) {
    let mut tokens = lex_formula(formula);
    while tokens.last().is_some_and(|token| token == ".") {
        tokens.pop();
    }
    let mut variables: BTreeMap<String, String> = BTreeMap::new();
    let mut slots = Vec::new();
    for token in &mut tokens {
        if token.starts_with('?')
            && token.len() > 1
            && token[1..].chars().any(|ch| ch.is_ascii_alphanumeric())
        {
            if let Some(canonical) = variables.get(token.as_str()) {
                *token = canonical.clone();
            } else {
                let canonical = canonical_var(slots.len());
                variables.insert(token.clone(), canonical.clone());
                slots.push(canonical.clone());
                *token = canonical;
            }
        }
    }
    let binary = [
        ":-", "->", "<-", ">=", "<=", "!=", "==", "=", "+", "-", "*", "/", "^", "&&", "||", "<",
        ">", ":",
    ];
    let mut out = String::new();
    for token in &tokens {
        if token == "," {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push_str(", ");
        } else if token == ")" {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push(')');
        } else if token == "(" {
            out.push('(');
        } else if binary.contains(&token.as_str()) {
            while out.ends_with(' ') {
                out.pop();
            }
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(token);
            out.push(' ');
        } else {
            if !out.is_empty() && !out.ends_with(' ') && !out.ends_with('(') {
                out.push(' ');
            }
            out.push_str(token);
        }
    }
    (out.trim().to_string(), slots)
}

fn formula_kind(kind: &str, tokens: &[String]) -> String {
    let kind = normalize_id(kind);
    if kind == "equation" || tokens.iter().any(|token| token == "=") {
        "equation".to_string()
    } else if kind == "claim" || kind == "definition" {
        kind
    } else {
        "rule".to_string()
    }
}

fn claim_unit_kind(kind: &str) -> Option<&'static str> {
    match kind {
        "rule" | "conditional" => Some("rule"),
        "equation" => Some("equation"),
        "claim" | "proposition" | "theorem" | "lemma" | "corollary" | "axiom" => Some("claim"),
        _ => None,
    }
}

fn ground_template(pred: &str, args: &[String]) -> String {
    let pred = normalize_id(pred);
    let args: Vec<String> = args.iter().map(|arg| normalize_id(arg)).collect();
    if args.is_empty() {
        pred
    } else {
        format!("{pred}({})", args.join(", "))
    }
}

fn build_claim_ledger(
    domains: &[DomainRecord],
    retracted: &[Retraction],
    evidence_map: &BTreeMap<String, AdmissionEvidence>,
) -> Vec<ClaimFingerprint> {
    type Bucket = BTreeSet<ClaimSpan>;
    let mut grouped: BTreeMap<(String, String, Vec<String>), Bucket> = BTreeMap::new();
    let retracted_ids: BTreeSet<&str> = retracted
        .iter()
        .map(|retraction| retraction.domain_id.as_str())
        .collect();
    for domain in domains {
        if retracted_ids.contains(domain.id.as_str()) {
            continue;
        }
        let provenance_spans: Vec<ClaimSpan> = domain
            .provenance
            .iter()
            .filter(|provenance| !provenance.source.trim().is_empty())
            .map(|provenance| ClaimSpan {
                source: provenance.source.clone(),
                source_hash: provenance.source_hash.clone(),
                locator: provenance.locator.clone(),
                domain_id: domain.id.clone(),
            })
            .collect();
        for law in &domain.laws {
            let tokens = lex_formula(&law.formula);
            let kind = formula_kind(&law.kind, &tokens);
            let (template, slots) = normalize_claim_formula(&law.formula);
            if template.is_empty() {
                continue;
            }
            let bucket = grouped.entry((kind, template, slots)).or_default();
            bucket.extend(provenance_spans.iter().cloned());
        }
        for fact in &domain.facts {
            if fact.pred.trim().is_empty() {
                continue;
            }
            let template = ground_template(&fact.pred, &fact.args);
            let bucket = grouped
                .entry(("claim".to_string(), template, Vec::new()))
                .or_default();
            bucket.extend(provenance_spans.iter().cloned());
        }
        let Some(evidence) = domain
            .admission
            .as_deref()
            .and_then(|evidence_id| evidence_map.get(evidence_id))
        else {
            continue;
        };
        for unit in &evidence.units {
            let Some(kind) = claim_unit_kind(&unit.kind) else {
                continue;
            };
            let name = normalize_id(&unit.name);
            if name.is_empty() {
                continue;
            }
            let template = format!("{kind}({name})");
            let bucket = grouped
                .entry((kind.to_string(), template, Vec::new()))
                .or_default();
            bucket.insert(ClaimSpan {
                source: evidence.source.clone(),
                source_hash: unit.source_hash.clone(),
                locator: unit.locator.clone(),
                domain_id: domain.id.clone(),
            });
        }
    }
    let mut fingerprints: Vec<ClaimFingerprint> = grouped
        .into_iter()
        .map(|((kind, template, slots), spans)| {
            let spans: Vec<ClaimSpan> = spans.into_iter().collect();
            let sources: Vec<String> = spans
                .iter()
                .map(|span| span.source.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let domains: Vec<String> = spans
                .iter()
                .map(|span| span.domain_id.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            ClaimFingerprint {
                id: claim_fingerprint_id(&kind, &template, &slots),
                kind,
                template,
                slots,
                support: sources.len(),
                sources,
                domains,
                spans,
            }
        })
        .collect();
    fingerprints.sort();
    fingerprints.dedup();
    fingerprints
}

fn strip_neg_identifier(pred: &str) -> (String, bool) {
    for prefix in ["not_", "neg_"] {
        if let Some(base) = pred.strip_prefix(prefix)
            && !base.is_empty()
        {
            return (base.to_string(), true);
        }
    }
    if pred == "not" || pred == "neg" {
        return (String::new(), true);
    }
    (pred.to_string(), false)
}

fn polarity_key(template: &str) -> Option<(String, bool)> {
    let template = template.trim();
    if template.is_empty() {
        return None;
    }
    if let Some((head, body)) = template.split_once(" :- ") {
        let (base_head, negated) = strip_atom_polarity(head)?;
        return Some((format!("{base_head} :- {body}"), negated));
    }
    if let Some(open) = template.find('(')
        && let Some(rest) = template[open + 1..].strip_suffix(')')
        && !rest.contains(',')
        && !rest.contains('(')
    {
        let (base, negated) = strip_neg_identifier(rest);
        if negated {
            return Some((format!("{}({base})", &template[..open]), true));
        }
    }
    strip_atom_polarity(template)
}

fn strip_atom_polarity(atom: &str) -> Option<(String, bool)> {
    let atom = atom.trim();
    if atom.is_empty() {
        return None;
    }
    let (atom, mut negated) = if let Some(rest) = atom.strip_prefix("not ") {
        (rest.trim_start(), true)
    } else if let Some(rest) = atom.strip_prefix("neg ") {
        (rest.trim_start(), true)
    } else {
        (atom, false)
    };
    let (pred, suffix) = match atom.find('(') {
        Some(open) => (&atom[..open], &atom[open..]),
        None => (atom, ""),
    };
    let (base, pred_negated) = strip_neg_identifier(pred);
    if base.is_empty() {
        return None;
    }
    negated ^= pred_negated;
    Some((format!("{base}{suffix}"), negated))
}

pub(crate) fn term_spans(
    domains: &[DomainRecord],
    retracted: &[Retraction],
    evidence_map: &BTreeMap<String, AdmissionEvidence>,
    term: &CanonicalTerm,
) -> Vec<ClaimSpan> {
    let mut needles: BTreeSet<&str> = term.aliases.iter().map(String::as_str).collect();
    needles.insert(term.name.as_str());
    let retracted_ids: BTreeSet<&str> = retracted
        .iter()
        .map(|retraction| retraction.domain_id.as_str())
        .collect();
    let mut spans = BTreeSet::new();
    for domain in domains {
        if retracted_ids.contains(domain.id.as_str()) || !term.domains.contains(&domain.id) {
            continue;
        }
        let mut found = false;
        if let Some(evidence) = domain
            .admission
            .as_deref()
            .and_then(|id| evidence_map.get(id))
        {
            for unit in &evidence.units {
                if needles.contains(unit.name.as_str()) {
                    found = true;
                    spans.insert(ClaimSpan {
                        source: evidence.source.clone(),
                        source_hash: unit.source_hash.clone(),
                        locator: unit.locator.clone(),
                        domain_id: domain.id.clone(),
                    });
                }
            }
        }
        if !found {
            for provenance in &domain.provenance {
                spans.insert(ClaimSpan {
                    source: provenance.source.clone(),
                    source_hash: provenance.source_hash.clone(),
                    locator: provenance.locator.clone(),
                    domain_id: domain.id.clone(),
                });
            }
        }
    }
    spans.into_iter().collect()
}

fn build_conflict_receipts(
    domains: &[DomainRecord],
    retracted: &[Retraction],
    evidence_map: &BTreeMap<String, AdmissionEvidence>,
    terms: &[CanonicalTerm],
    fingerprints: &[ClaimFingerprint],
    candidates: &[DomainCandidate],
) -> Vec<ConflictReceipt> {
    let mut receipts = Vec::new();
    let term_by_name: BTreeMap<&str, &CanonicalTerm> = terms
        .iter()
        .map(|term| (term.name.as_str(), term))
        .collect();
    for term in terms.iter().filter(|term| term.kind == "conflict") {
        let kinds = term
            .kinds
            .iter()
            .map(|(kind, ids)| format!("{kind}={}", ids.join("+")))
            .collect::<Vec<_>>()
            .join("|");
        let witness = format!("term_kind_conflict:{}:{kinds}", term.name);
        let spans = term_spans(domains, retracted, evidence_map, term);
        let domains = term.domains.clone();
        receipts.push(ConflictReceipt {
            id: conflict_receipt_id(
                "term_kind_conflict",
                &term.name,
                &witness,
                "record",
                &domains,
                &[],
                &spans,
            ),
            kind: "term_kind_conflict".to_string(),
            subject: term.name.clone(),
            witness,
            action: "record".to_string(),
            domains,
            candidates: Vec::new(),
            spans,
        });
    }
    let mut alias_owners: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for term in terms {
        for alias in &term.aliases {
            alias_owners
                .entry(alias.clone())
                .or_default()
                .insert(term.name.clone());
        }
    }
    for (alias, owners) in alias_owners {
        let mut colliding = owners.clone();
        if let Some(owner) = term_by_name.get(alias.as_str()) {
            colliding.insert(owner.name.clone());
        }
        if colliding.len() <= 1 {
            continue;
        }
        let witness = format!(
            "alias_collision:{alias}:{}",
            colliding.iter().cloned().collect::<Vec<_>>().join("|")
        );
        let mut colliding_domains = BTreeSet::new();
        let mut spans = BTreeSet::new();
        for name in &colliding {
            let Some(term) = term_by_name.get(name.as_str()) else {
                continue;
            };
            colliding_domains.extend(term.domains.iter().cloned());
            spans.extend(term_spans(domains, retracted, evidence_map, term));
        }
        let domains: Vec<String> = colliding_domains.into_iter().collect();
        let spans: Vec<ClaimSpan> = spans.into_iter().collect();
        receipts.push(ConflictReceipt {
            id: conflict_receipt_id(
                "alias_collision",
                &alias,
                &witness,
                "record",
                &domains,
                &[],
                &spans,
            ),
            kind: "alias_collision".to_string(),
            subject: alias,
            witness,
            action: "record".to_string(),
            domains,
            candidates: Vec::new(),
            spans,
        });
    }
    let mut polarity: BTreeMap<(String, String), BTreeMap<bool, Vec<&ClaimFingerprint>>> =
        BTreeMap::new();
    for fingerprint in fingerprints {
        if fingerprint.kind == "equation" {
            continue;
        }
        if let Some((base, negated)) = polarity_key(&fingerprint.template) {
            polarity
                .entry((fingerprint.kind.clone(), base))
                .or_default()
                .entry(negated)
                .or_default()
                .push(fingerprint);
        }
    }
    for ((kind, base), mut sides) in polarity {
        let Some(positive) = sides.remove(&false) else {
            continue;
        };
        let Some(negative) = sides.remove(&true) else {
            continue;
        };
        let mut domains = BTreeSet::new();
        let mut spans = BTreeSet::new();
        let mut positive_ids = Vec::new();
        let mut negative_ids = Vec::new();
        for fingerprint in &positive {
            domains.extend(fingerprint.domains.iter().cloned());
            spans.extend(fingerprint.spans.iter().cloned());
            positive_ids.push(fingerprint.id.clone());
        }
        for fingerprint in &negative {
            domains.extend(fingerprint.domains.iter().cloned());
            spans.extend(fingerprint.spans.iter().cloned());
            negative_ids.push(fingerprint.id.clone());
        }
        let receipt_kind = match kind.as_str() {
            "rule" => "rule_contradiction".to_string(),
            "claim" => "claim_contradiction".to_string(),
            other => format!("{other}_contradiction"),
        };
        let witness = format!(
            "contradiction:{base}:positive={};negative={}",
            positive_ids.join("+"),
            negative_ids.join("+")
        );
        let domains: Vec<String> = domains.into_iter().collect();
        let spans: Vec<ClaimSpan> = spans.into_iter().collect();
        receipts.push(ConflictReceipt {
            id: conflict_receipt_id(
                &receipt_kind,
                &base,
                &witness,
                "record",
                &domains,
                &[],
                &spans,
            ),
            kind: receipt_kind,
            subject: base,
            witness,
            action: "record".to_string(),
            domains,
            candidates: Vec::new(),
            spans,
        });
    }
    for candidate in candidates {
        let Some(cause) = candidate.cause.as_deref() else {
            continue;
        };
        if !(cause.starts_with("counterexample")
            || cause.contains("conflict")
            || cause.starts_with("contradiction"))
        {
            continue;
        }
        let action = if candidate.status == "refused" {
            "refuse"
        } else {
            "quarantine"
        };
        let spans: Vec<ClaimSpan> = candidate
            .provenance
            .iter()
            .map(|provenance| ClaimSpan {
                source: provenance.source.clone(),
                source_hash: provenance.source_hash.clone(),
                locator: provenance.locator.clone(),
                domain_id: candidate.id.clone(),
            })
            .collect();
        let candidates = vec![candidate.id.clone()];
        receipts.push(ConflictReceipt {
            id: conflict_receipt_id(
                "candidate_conflict",
                &candidate.name,
                cause,
                action,
                &[],
                &candidates,
                &spans,
            ),
            kind: "candidate_conflict".to_string(),
            subject: candidate.name.clone(),
            witness: cause.to_string(),
            action: action.to_string(),
            domains: Vec::new(),
            candidates,
            spans,
        });
    }
    receipts.sort();
    receipts.dedup();
    receipts
}

fn candidate_claim_entries(
    candidate: &DomainCandidate,
    evidence: Option<&AdmissionEvidence>,
) -> Vec<(String, String)> {
    let mut entries: Vec<(String, String)> = Vec::new();
    for law in &candidate.laws {
        let tokens = lex_formula(&law.formula);
        let kind = formula_kind(&law.kind, &tokens);
        let (template, _) = normalize_claim_formula(&law.formula);
        if !template.is_empty() {
            entries.push((kind, template));
        }
    }
    for fact in &candidate.facts {
        if !fact.pred.trim().is_empty() {
            entries.push(("claim".to_string(), ground_template(&fact.pred, &fact.args)));
        }
    }
    if let Some(evidence) = evidence {
        for unit in &evidence.units {
            let Some(kind) = claim_unit_kind(&unit.kind) else {
                continue;
            };
            let name = normalize_id(&unit.name);
            if !name.is_empty() {
                entries.push((kind.to_string(), format!("{kind}({name})")));
            }
        }
    }
    entries.sort();
    entries.dedup();
    entries
}

fn domain_claim_entries(
    domain: &DomainRecord,
    evidence: Option<&AdmissionEvidence>,
) -> Vec<(String, String)> {
    let mut entries: Vec<(String, String)> = Vec::new();
    for law in &domain.laws {
        let tokens = lex_formula(&law.formula);
        let kind = formula_kind(&law.kind, &tokens);
        let (template, _) = normalize_claim_formula(&law.formula);
        if !template.is_empty() {
            entries.push((kind, template));
        }
    }
    for fact in &domain.facts {
        if !fact.pred.trim().is_empty() {
            entries.push(("claim".to_string(), ground_template(&fact.pred, &fact.args)));
        }
    }
    if let Some(evidence) = evidence {
        for unit in &evidence.units {
            let Some(kind) = claim_unit_kind(&unit.kind) else {
                continue;
            };
            let name = normalize_id(&unit.name);
            if !name.is_empty() {
                entries.push((kind.to_string(), format!("{kind}({name})")));
            }
        }
    }
    entries.sort();
    entries.dedup();
    entries
}

const MIN_OVERLAP_SHARED_TERMS: usize = 3;
const MIN_OVERLAP_SHARED_CLAIMS: usize = 2;
const MIN_OVERLAP_BPS: u32 = 5_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EvidenceOverlap {
    pub schema_match: bool,
    pub terms_shared: usize,
    pub terms_union: usize,
    pub claims_shared: usize,
    pub claims_union: usize,
}

impl EvidenceOverlap {
    fn ratio_bps(shared: usize, union: usize) -> u32 {
        if union == 0 {
            0
        } else {
            (shared as u64 * 10_000 / union as u64) as u32
        }
    }

    pub fn is_duplicate(&self) -> bool {
        self.schema_match
            && ((self.terms_shared >= MIN_OVERLAP_SHARED_TERMS
                && Self::ratio_bps(self.terms_shared, self.terms_union) >= MIN_OVERLAP_BPS)
                || (self.claims_shared >= MIN_OVERLAP_SHARED_CLAIMS
                    && Self::ratio_bps(self.claims_shared, self.claims_union) >= MIN_OVERLAP_BPS))
    }

    pub fn witness(&self) -> String {
        format!(
            "evidence_overlap:schema={};terms={}/{};claims={}/{}",
            self.schema_match,
            self.terms_shared,
            self.terms_union,
            self.claims_shared,
            self.claims_union
        )
    }
}

pub(crate) fn evidence_overlap(
    candidate: &DomainCandidate,
    evidence: &AdmissionEvidence,
    target: &DomainRecord,
    model: &DomainModel,
) -> EvidenceOverlap {
    let target_schema = target
        .admission
        .as_deref()
        .and_then(|id| model.evidence.get(id))
        .map(|target_evidence| target_evidence.schema.as_str());
    let schema_match = target_schema == Some(evidence.schema.as_str());
    let candidate_terms: BTreeSet<&str> = candidate
        .concepts
        .iter()
        .map(|concept| concept.name.as_str())
        .collect();
    let target_terms: BTreeSet<&str> = target
        .concepts
        .iter()
        .map(|concept| concept.name.as_str())
        .collect();
    let terms_shared = candidate_terms.intersection(&target_terms).count();
    let terms_union = candidate_terms.union(&target_terms).count();
    let candidate_claims: BTreeSet<(String, String)> =
        candidate_claim_entries(candidate, Some(evidence))
            .into_iter()
            .collect();
    let target_evidence = target
        .admission
        .as_deref()
        .and_then(|id| model.evidence.get(id));
    let target_claims: BTreeSet<(String, String)> = domain_claim_entries(target, target_evidence)
        .into_iter()
        .collect();
    let claims_shared = candidate_claims.intersection(&target_claims).count();
    let claims_union = candidate_claims.union(&target_claims).count();
    EvidenceOverlap {
        schema_match,
        terms_shared,
        terms_union,
        claims_shared,
        claims_union,
    }
}

/// Check a candidate's explicit claims/rules against active fingerprints and
/// return a named counterexample when its polarity contradicts an active one.
pub(crate) fn candidate_contradiction(
    model: &DomainModel,
    candidate: &DomainCandidate,
) -> Option<String> {
    let evidence = candidate
        .admission
        .as_deref()
        .and_then(|id| model.evidence.get(id));
    let entries = candidate_claim_entries(candidate, evidence);
    let existing = build_claim_ledger(&model.domains, &model.retracted, &model.evidence);
    let mut active_polarity: BTreeMap<(String, String), BTreeSet<bool>> = BTreeMap::new();
    for fingerprint in &existing {
        if fingerprint.kind == "equation" {
            continue;
        }
        if let Some((base, negated)) = polarity_key(&fingerprint.template) {
            active_polarity
                .entry((fingerprint.kind.clone(), base))
                .or_default()
                .insert(negated);
        }
    }
    let mut candidate_polarity: BTreeMap<(String, String), BTreeSet<bool>> = BTreeMap::new();
    for (kind, template) in &entries {
        if kind == "equation" {
            continue;
        }
        if let Some((base, negated)) = polarity_key(template) {
            candidate_polarity
                .entry((kind.clone(), base))
                .or_default()
                .insert(negated);
        }
    }
    for (key, sides) in candidate_polarity {
        if sides.len() > 1 {
            return Some(format!("counterexample:contradiction:{}", key.1));
        }
        if sides.len() == 1
            && let Some(active) = active_polarity.get(&key)
            && active.len() == 1
            && active != &sides
        {
            return Some(format!("counterexample:contradiction:{}", key.1));
        }
    }
    None
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerStats {
    pub terms: usize,
    pub term_conflicts: usize,
    pub multi_source_terms: usize,
    pub term_support: BTreeMap<String, usize>,
    pub fingerprints: usize,
    pub fingerprint_spans: usize,
    pub multi_source_fingerprints: usize,
    pub fingerprint_support: BTreeMap<String, usize>,
    pub fingerprint_kinds: BTreeMap<String, usize>,
    pub active_contributions: usize,
    pub conflict_receipts: usize,
    pub receipt_kinds: BTreeMap<String, usize>,
    pub receipt_actions: BTreeMap<String, usize>,
    pub covered_by: usize,
    pub covered_by_witnesses: BTreeMap<String, usize>,
}

impl DomainModel {
    pub fn ledger_stats(&self) -> LedgerStats {
        let mut stats = LedgerStats {
            terms: self.terms.len(),
            conflict_receipts: self.conflict_receipts.len(),
            ..LedgerStats::default()
        };
        for term in &self.terms {
            if term.kind == "conflict" {
                stats.term_conflicts += 1;
            }
            if term.support > 1 {
                stats.multi_source_terms += 1;
            }
            *stats
                .term_support
                .entry(term.support.to_string())
                .or_default() += 1;
        }
        for fingerprint in &self.fingerprints {
            stats.fingerprints += 1;
            stats.fingerprint_spans += fingerprint.spans.len();
            if fingerprint.support > 1 {
                stats.multi_source_fingerprints += 1;
            }
            *stats
                .fingerprint_support
                .entry(fingerprint.support.to_string())
                .or_default() += 1;
            *stats
                .fingerprint_kinds
                .entry(fingerprint.kind.clone())
                .or_default() += 1;
        }
        let active_contributions = self.active_contributions();
        stats.active_contributions = active_contributions.len();
        for contribution in active_contributions {
            if contribution.relation != "covered_by" {
                continue;
            }
            stats.covered_by += 1;
            let witness = match contribution.witness.as_deref() {
                Some(witness) if witness.starts_with("evidence_overlap:") => "evidence_overlap",
                Some(witness) => witness,
                None => "legacy_name",
            };
            *stats
                .covered_by_witnesses
                .entry(witness.to_string())
                .or_default() += 1;
        }
        for receipt in &self.conflict_receipts {
            *stats.receipt_kinds.entry(receipt.kind.clone()).or_default() += 1;
            *stats
                .receipt_actions
                .entry(receipt.action.clone())
                .or_default() += 1;
        }
        stats
    }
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contributions: Vec<Contribution>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terms: Vec<CanonicalTerm>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fingerprints: Vec<ClaimFingerprint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflict_receipts: Vec<ConflictReceipt>,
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
            contributions: Vec::new(),
            terms: Vec::new(),
            fingerprints: Vec::new(),
            conflict_receipts: Vec::new(),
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
            "contributions": self.contributions,
        });
        let mut payload = payload;
        if !self.terms.is_empty() {
            payload["terms"] = json!(self.terms);
        }
        if !self.fingerprints.is_empty() {
            payload["fingerprints"] = json!(self.fingerprints);
        }
        if !self.conflict_receipts.is_empty() {
            payload["conflict_receipts"] = json!(self.conflict_receipts);
        }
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
        self.contributions.sort();
        self.contributions.dedup();
        self.links.sort();
        self.links.dedup();
        self.retracted.sort();
        self.retracted.dedup();
        self.terms = build_term_ledger(&self.domains, &self.retracted);
        self.fingerprints = build_claim_ledger(&self.domains, &self.retracted, &self.evidence);
        self.conflict_receipts = build_conflict_receipts(
            &self.domains,
            &self.retracted,
            &self.evidence,
            &self.terms,
            &self.fingerprints,
            &self.candidates,
        );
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
            crate::privacy::verify_scope(&domain.scope.to_privacy_scope())?;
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
                || !domain
                    .laws
                    .iter()
                    .any(|law| law_is_anchored(&domain.name, &domain.kind, &domain.concepts, law))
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
        if !self.terms.is_empty() {
            let expected_terms = build_term_ledger(&self.domains, &self.retracted);
            if self.terms != expected_terms {
                return Err("domain model: canonical term ledger is stale or tampered".to_string());
            }
            let mut term_ids = BTreeSet::new();
            for term in &self.terms {
                if term.id != canonical_term_id(&term.name)
                    || !term_ids.insert(term.id.as_str())
                    || term.name.trim().is_empty()
                    || term.kind.trim().is_empty()
                    || term.support != term.sources.len()
                    || term
                        .domains
                        .iter()
                        .any(|domain| !domain_ids.contains(domain.as_str()))
                {
                    return Err(format!(
                        "domain model: canonical term `{}` is malformed",
                        term.name
                    ));
                }
            }
        }
        if !self.fingerprints.is_empty() {
            let expected = build_claim_ledger(&self.domains, &self.retracted, &self.evidence);
            if self.fingerprints != expected {
                return Err(
                    "domain model: claim fingerprint ledger is stale or tampered".to_string(),
                );
            }
            let mut fingerprint_ids = BTreeSet::new();
            for fingerprint in &self.fingerprints {
                if fingerprint.id
                    != claim_fingerprint_id(
                        &fingerprint.kind,
                        &fingerprint.template,
                        &fingerprint.slots,
                    )
                    || !fingerprint_ids.insert(fingerprint.id.as_str())
                    || fingerprint.template.trim().is_empty()
                    || fingerprint.support != fingerprint.sources.len()
                    || fingerprint.spans.is_empty()
                    || fingerprint
                        .spans
                        .iter()
                        .any(|span| !domain_ids.contains(span.domain_id.as_str()))
                {
                    return Err(format!(
                        "domain model: claim fingerprint `{}` is malformed",
                        fingerprint.template
                    ));
                }
            }
        }
        if !self.terms.is_empty()
            || !self.fingerprints.is_empty()
            || !self.conflict_receipts.is_empty()
        {
            let expected = build_conflict_receipts(
                &self.domains,
                &self.retracted,
                &self.evidence,
                &self.terms,
                &self.fingerprints,
                &self.candidates,
            );
            if self.conflict_receipts != expected {
                return Err(
                    "domain model: conflict receipt ledger is stale or tampered".to_string()
                );
            }
            let mut receipt_ids = BTreeSet::new();
            for receipt in &self.conflict_receipts {
                if receipt.id
                    != conflict_receipt_id(
                        &receipt.kind,
                        &receipt.subject,
                        &receipt.witness,
                        &receipt.action,
                        &receipt.domains,
                        &receipt.candidates,
                        &receipt.spans,
                    )
                    || !receipt_ids.insert(receipt.id.as_str())
                    || receipt.kind.trim().is_empty()
                    || receipt.subject.trim().is_empty()
                    || receipt.witness.trim().is_empty()
                    || receipt.action.trim().is_empty()
                    || receipt.spans.is_empty()
                {
                    return Err(format!(
                        "domain model: conflict receipt `{}` is malformed",
                        receipt.subject
                    ));
                }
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
                "quarantined" | "promoted" | "refused" | "covered_by"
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
                if candidate.status == "promoted" || candidate.status == "covered_by" {
                    crate::domain_induct::verify_admission(admission).map_err(|reason| {
                        format!(
                            "domain model: candidate `{}` admission: {reason}",
                            candidate.id
                        )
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
        for contribution in &self.contributions {
            if contribution.id != contribution.compute_id() {
                return Err(format!(
                    "domain model: contribution `{}` hash mismatch",
                    contribution.id
                ));
            }
            if !domain_ids.contains(contribution.target_domain.as_str())
                || contribution.source.trim().is_empty()
                || contribution.source_hash.trim().is_empty()
                || contribution.relation.trim().is_empty()
                || contribution.term.trim().is_empty()
                || contribution.kind.trim().is_empty()
                || contribution.locator.trim().is_empty()
                || !contribution.locator.contains("line:")
            {
                return Err(format!(
                    "domain model: contribution `{}` has an invalid endpoint/evidence",
                    contribution.id
                ));
            }
            if contribution.relation == "covered_by" {
                let evidence_id = contribution.evidence.as_deref().ok_or_else(|| {
                    format!(
                        "domain model: covered_by contribution `{}` lacks candidate evidence",
                        contribution.id
                    )
                })?;
                let evidence = self.evidence.get(evidence_id).ok_or_else(|| {
                    format!(
                        "domain model: covered_by contribution `{}` names missing evidence `{evidence_id}`",
                        contribution.id
                    )
                })?;
                let target = self
                    .domains
                    .iter()
                    .find(|domain| domain.id == contribution.target_domain)
                    .ok_or_else(|| {
                        format!(
                            "domain model: covered_by contribution `{}` names missing target",
                            contribution.id
                        )
                    })?;
                let candidate = self
                    .candidates
                    .iter()
                    .find(|candidate| candidate.admission.as_deref() == Some(evidence_id))
                    .ok_or_else(|| {
                        format!(
                            "domain model: covered_by contribution `{}` has no matching candidate",
                            contribution.id
                        )
                    })?;
                let witness_ok = match contribution.witness.as_deref() {
                    Some(witness) if witness.starts_with("evidence_overlap:") => {
                        let overlap = evidence_overlap(candidate, evidence, target, self);
                        overlap.is_duplicate() && overlap.witness() == witness
                    }
                    Some("name_exact") => candidate.name == target.name,
                    Some("name_similar") => {
                        crate::domain_induct::domain_names_similar(&candidate.name, &target.name)
                            || crate::domain_induct::domain_names_similar_legacy(
                                &candidate.name,
                                &target.name,
                            )
                    }
                    None => {
                        crate::domain_induct::domain_names_similar(&candidate.name, &target.name)
                            || crate::domain_induct::domain_names_similar_legacy(
                                &candidate.name,
                                &target.name,
                            )
                    }
                    Some(_) => false,
                };
                if !evidence.admitted
                    || evidence.source != contribution.source
                    || evidence.source_hash != contribution.source_hash
                    || !evidence
                        .units
                        .iter()
                        .any(|unit| unit.locator == contribution.locator)
                    || !witness_ok
                {
                    return Err(format!(
                        "domain model: covered_by contribution `{}` is incompatible with its evidence",
                        contribution.id
                    ));
                }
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
    pub fn verify_links(
        &self,
        shape_model: Option<&crate::model::ShapeModel>,
    ) -> Result<(), String> {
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

    pub fn active_contributions(&self) -> Vec<&Contribution> {
        self.contributions
            .iter()
            .filter(|contribution| !self.is_retracted(&contribution.target_domain))
            .collect()
    }

    pub fn retract(&mut self, domain_id: &str, reason: &str) -> Result<String, String> {
        if !self.domains.iter().any(|domain| domain.id == domain_id) {
            return Err(format!("domain model: domain `{domain_id}` not found"));
        }
        if self.is_retracted(domain_id) {
            return Err(format!(
                "domain model: domain `{domain_id}` is already retracted"
            ));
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

    /// Emit the domain model's limited-mirror report: the active domains and
    /// laws with scope/falsifier, retracted/quarantined omissions, and every
    /// revision trigger.
    pub fn mirror_report(&self) -> DomainMirrorReport {
        let mut active_domains = Vec::new();
        let mut laws = Vec::new();
        let mut omissions = Vec::new();
        let mut revision_triggers = Vec::new();
        for domain in &self.domains {
            if self.is_retracted(&domain.id) {
                omissions.push(format!(
                    "retracted domain `{}` omitted from answers",
                    domain.id
                ));
                continue;
            }
            active_domains.push(domain.id.clone());
            for law in &domain.laws {
                let falsifier = law.falsifier();
                laws.push(DomainLawMirror {
                    domain: domain.id.clone(),
                    law: law.name.clone(),
                    scope: law.scope_label(),
                    falsifier: falsifier.clone(),
                });
                revision_triggers.push(format!("{}/{}: {falsifier}", domain.id, law.name));
            }
            omissions.push(format!(
                "domain `{}` omits any request outside its declared kind `{}` and anchored pack",
                domain.id, domain.kind
            ));
        }
        for candidate in &self.candidates {
            if candidate.status != "promoted" {
                omissions.push(format!(
                    "candidate `{}` ({}) omitted: {}",
                    candidate.id,
                    candidate.status,
                    candidate.cause.as_deref().unwrap_or("unpromoted")
                ));
            }
        }
        for receipt in &self.conflict_receipts {
            revision_triggers.push(format!(
                "conflict `{}`: {}",
                receipt.subject, receipt.witness
            ));
        }
        DomainMirrorReport {
            active_domains,
            laws,
            omissions,
            revision_triggers,
        }
    }

    pub fn answer_question(&self, question: &str) -> DomainAnswer {
        answer_question(self, question)
    }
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
        || [
            "the ", "a ", "an ", "this ", "that ", "these ", "those ", "in this ",
        ]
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
    contributions: Vec<crate::domain_induct::PendingContribution>,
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
        "it",
        "its",
        "they",
        "them",
        "their",
        "he",
        "him",
        "his",
        "she",
        "her",
        "we",
        "us",
        "you",
        "your",
        "i",
        "this",
        "that",
        "these",
        "those",
        "there",
        "here",
        "one",
        "which",
        "what",
        "who",
        "where",
        "when",
        "something",
        "everything",
        "anything",
        "nothing",
        "although",
        "because",
        "therefore",
        "thus",
        "however",
        "usually",
        "everyone",
        "anyone",
        "someone",
        "thi",
        "a",
        "an",
        "the",
        "and",
        "or",
        "but",
        "if",
        "then",
        "than",
        "also",
        "only",
        "very",
        "just",
        "been",
        "being",
        "was",
        "were",
        "is",
        "are",
        "has",
        "have",
        "had",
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
    for cue in ["if ", "when ", "whenever ", "provided that ", "given that "] {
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
    let narrative_head: String = text
        .chars()
        .take(4000)
        .collect::<String>()
        .to_ascii_lowercase();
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
        if line.is_empty() || line.starts_with('#') || learn::ocr_noise_reason(line).is_some() {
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
        if sentence_line && let Some((subject, rest)) = line.split_once(" specializes ") {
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
        if sentence_line && let Some((subject, rest)) = line.split_once(" is defined as ") {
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
                contributions: Vec::new(),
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
            contributions: Vec::new(),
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
        contributions: Vec::new(),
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
                section.source == key && section.source_hash == hash && section.has_domain_form()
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
            return Err(format!(
                "blessed pack {} hash mismatch",
                pack_path.display()
            ));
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
    let pack =
        DomainPack::parse(text).map_err(|reason| format!("blessed domain pack {key}: {reason}"))?;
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
        contributions: Vec::new(),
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

mod train;
pub use train::{
    DomainTrainEvent, train_domains, train_domains_with_core, train_domains_with_seeds,
    train_domains_with_seeds_progress,
};

/// Collect the global library's readable text documents as domain sources.
/// Folder PDFs with fresh text mirrors are included; a missing mirror or a
/// non-text plain file is a named refusal, never silently skipped.
pub fn library_inputs() -> Result<Vec<TrainInput>, String> {
    learn::library_inputs()
}

pub fn scaffold_domain_inputs(root: &Path) -> Result<Vec<TrainInput>, String> {
    learn::directory_inputs(root, "dir", false)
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
    let mut ledger = crate::ledger::load(dir)?.unwrap_or_default();
    crate::ledger::repair_domain_projection(dir, &mut ledger)?;
    if let Some(retraction) = model
        .retracted
        .iter()
        .find(|retraction| retraction.domain_id == domain_id)
    {
        ledger.append_once(crate::ledger::LearningEvent::Retract {
            retraction: retraction.clone(),
        });
    }
    let mut manifest = load_domain_manifest(dir)?.unwrap_or_default();
    manifest.model_id = new_id.clone();
    manifest.exchanges = ledger.exchanges(Some("domain-model"));
    crate::ledger::append_domain_projection(&mut ledger, &model)?;
    crate::ledger::save(dir, &ledger)?;
    save_domain_model(dir, &model, &manifest)?;
    let _ = crate::form_model::refresh_holon_projections(Some(dir));
    Ok(model)
}

fn auto_domain_from_source(model: &DomainModel, domain: &DomainRecord, source_key: &str) -> bool {
    domain
        .admission
        .as_ref()
        .and_then(|evidence_id| model.evidence.get(evidence_id))
        .is_some_and(|evidence| evidence.source == source_key)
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
        assert!(
            candidate
                .laws
                .iter()
                .all(|law| !law.formula.contains("where"))
        );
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
            shape_model
                .shapes
                .iter()
                .map(|shape| &shape.scheme)
                .collect::<Vec<_>>()
        );
        let report = train_domains(&models, vec![input()]).unwrap();
        assert_eq!(report.promoted, 0, "{report:?}");
        assert_eq!(report.quarantined, 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        assert!(model.domains.is_empty());
        assert!(
            model
                .expectations
                .iter()
                .all(|expectation| { expectation.kind != "conditional_rule" })
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn natural_conditionals_extract_canonical_rules_and_promote_with_proof() {
        let dir = scratch("prose-rule");
        let models = dir.join("models");
        let seed = "AtmosphericPhenomenon requires a sky that is wet.\n";
        let prose = "Sky is an atmospheric phenomenon.\nIf the sky is dark, then the sky is wet.\nThe sky is dark.\nFor example, if the sky is blue, then the sky is warm.\n";
        let report = train_text(&dir, &models, &[("seed.md", seed), ("prose.md", prose)]);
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
        assert!(
            domain
                .facts
                .iter()
                .any(|fact| fact.pred == "classified_as" && fact.args == ["sky", "dark"])
        );
        let pack = DomainPack::parse(&domain.pack_text).unwrap();
        assert!(pack.derives("classified_as", &["sky", "wet"]));
        assert!(!domain.laws.iter().any(|law| law.formula.contains("warm")));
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
        let report = train_text(&dir, &models, &[("seed.md", seed), ("example.md", example)]);
        assert_eq!(report.promoted, 0, "{report:?}");
        assert!(report.refused >= 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        assert!(model.domains.is_empty());
        assert!(
            model
                .expectations
                .iter()
                .all(|expectation| expectation.satisfied_by.is_none())
        );

        let generic = "String type is a great example.\nIf the sky is dark, then the sky is wet.\nThe sky is dark.\n";
        let generic_report = train_text(&dir, &models, &[("generic.md", generic)]);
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
        assert!(
            candidate
                .concepts
                .iter()
                .any(|concept| concept.name == "carrier")
        );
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
            shape_model
                .shapes
                .iter()
                .map(|shape| &shape.scheme)
                .collect::<Vec<_>>()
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
        assert!(!report.exploration.curiosity.is_empty());
        assert!(
            report.exploration.accepted + report.exploration.rejected
                >= report.exploration.hypotheses.len()
        );
        for exchange in &report.exploration.exchanges {
            exchange.verify().unwrap();
            assert_eq!(exchange.teacher, "shape-model");
            assert_eq!(exchange.student, "domain-model");
        }
        let domain_manifest = crate::domain::load_domain_manifest(&models)
            .unwrap()
            .unwrap();
        domain_manifest.verify().unwrap();
        assert!(
            report
                .exploration
                .ablations
                .iter()
                .any(|ablation| { ablation.kind == "form_retrieval" })
        );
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
        assert!(
            model
                .expectations
                .iter()
                .any(|expectation| expectation.origin == "core:domain-core"
                    && expectation.satisfied_by.is_some())
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn blessed_catalog_branches_fill_core_expectations_and_derive_held_out_proofs() {
        let dir = scratch("blessed");
        let models = dir.join("models");
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../domains");
        let core = base.join("core.rhl");
        let catalog = base.join("catalog.json");
        let report =
            train_domains_with_seeds(&models, Vec::new(), Some(&core), Some(&catalog)).unwrap();
        assert_eq!(report.core_expectations, 8, "{report:?}");
        assert_eq!(report.blessed_packs, 7, "{report:?}");
        assert_eq!(report.promoted, 7, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        let names: Vec<_> = model
            .domains
            .iter()
            .map(|domain| domain.name.as_str())
            .collect();
        for expected in [
            "formal_logic",
            "mathematics",
            "calculus",
            "clifford_algebra",
            "common_law",
            "constitutional_law",
            "wgsl",
        ] {
            assert!(
                names.contains(&expected),
                "{expected} missing from {names:?}"
            );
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
        assert!(calculus_pack.derives("integrable_on_closed_interval", &["sample_function"]));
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
        assert!(
            constitutional_pack.derives("uses", &["constitutional_law", "written_constitution"])
        );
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
        assert!(
            model
                .expectations
                .iter()
                .filter(|expectation| expectation.origin == "core:domain-core")
                .all(|expectation| expectation.satisfied_by.is_some())
        );
        // Branch expectations come from parent packs, never self-approval.
        assert!(
            model
                .expectations
                .iter()
                .filter(|expectation| expectation.origin == "blessed:mathematics")
                .all(
                    |expectation| expectation.satisfied_by.as_deref().is_some_and(|id| model
                        .domains
                        .iter()
                        .any(|domain| domain.id == id && domain.name == "calculus"))
                )
        );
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
        catalog_json["blessed"][1]["pack"] = serde_json::json!(
            base.join("formal-logic.rhl")
                .canonicalize()
                .unwrap()
                .to_string_lossy()
                .to_string()
        );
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
        let report = train_domains_with_seeds(&models, Vec::new(), None, Some(&catalog)).unwrap();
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
        let ledger = crate::ledger::load(&models).unwrap().unwrap();
        ledger.verify().unwrap();
        assert!(
            ledger
                .retractions()
                .iter()
                .any(|retraction| retraction.domain_id == domain_id)
        );
        let manifest = crate::domain::load_domain_manifest(&models)
            .unwrap()
            .unwrap();
        ledger.verify_domain_projection(&after, &manifest).unwrap();
        assert!(matches!(
            after.answer_question("what is sky?"),
            DomainAnswer::Unmatched
        ));
        assert!(retract_domain(&models, &domain_id, "again").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn claim_formula_normalization_canonicalizes_slots_and_spacing() {
        let (template, slots) = normalize_claim_formula(
            "  Uses( ?Subject ,?Object ) :- HasComponent( ?Subject , ?Object ) . ",
        );
        assert_eq!(template, "uses(?x, ?y) :- hascomponent(?x, ?y)");
        assert_eq!(slots, vec!["?x".to_string(), "?y".to_string()]);
        let (renamed, renamed_slots) =
            normalize_claim_formula("uses(?a, ?b) :- hascomponent(?a, ?b).");
        assert_eq!(template, renamed);
        assert_eq!(slots, renamed_slots);
    }

    #[test]
    fn conflict_receipts_name_kind_alias_and_contradiction_witnesses() {
        let terms = vec![
            CanonicalTerm {
                id: canonical_term_id("function"),
                name: "function".to_string(),
                kind: "conflict".to_string(),
                aliases: Vec::new(),
                domains: vec!["d1".to_string(), "d2".to_string()],
                sources: vec!["book:d1".to_string(), "book:d2".to_string()],
                support: 2,
                kinds: BTreeMap::from([
                    ("function".to_string(), vec!["d1".to_string()]),
                    ("type".to_string(), vec!["d2".to_string()]),
                ]),
            },
            CanonicalTerm {
                id: canonical_term_id("color"),
                name: "color".to_string(),
                kind: "property".to_string(),
                aliases: vec!["colour".to_string()],
                domains: vec!["d1".to_string()],
                sources: vec!["book:d1".to_string()],
                support: 1,
                kinds: BTreeMap::from([("property".to_string(), vec!["d1".to_string()])]),
            },
            CanonicalTerm {
                id: canonical_term_id("colour"),
                name: "colour".to_string(),
                kind: "property".to_string(),
                aliases: Vec::new(),
                domains: vec!["d2".to_string()],
                sources: vec!["book:d2".to_string()],
                support: 1,
                kinds: BTreeMap::from([("property".to_string(), vec!["d2".to_string()])]),
            },
        ];
        let claim = |kind: &str, template: &str, domain: &str| {
            let slots = if kind == "rule" {
                vec!["?x".to_string()]
            } else {
                Vec::new()
            };
            ClaimFingerprint {
                id: claim_fingerprint_id(kind, template, &slots),
                kind: kind.to_string(),
                template: template.to_string(),
                slots,
                support: 1,
                sources: vec![format!("book:{domain}")],
                domains: vec![domain.to_string()],
                spans: vec![domain_span_placeholder(domain)],
            }
        };
        let fingerprints = vec![
            claim("claim", "claim(alpha)", "d1"),
            claim("claim", "claim(not_alpha)", "d2"),
            claim("rule", "holds(?x) :- base(?x)", "d1"),
            claim("rule", "not_holds(?x) :- base(?x)", "d2"),
        ];
        let candidate = DomainCandidate {
            id: "candidate_q".to_string(),
            name: "conflicted".to_string(),
            display: "Conflicted".to_string(),
            kind: "structure".to_string(),
            concepts: Vec::new(),
            signatures: Vec::new(),
            laws: Vec::new(),
            relations: Vec::new(),
            facts: Vec::new(),
            pack_name: None,
            pack_text: None,
            pack_hash: None,
            tier: DOMAIN_TIER_INFERRED.to_string(),
            scope: DomainScope::Shared,
            status: "quarantined".to_string(),
            cause: Some("concept_kind_conflict:alpha:type vs function".to_string()),
            expectation_id: None,
            licensed_quotes: Vec::new(),
            admission: None,
            provenance: vec![DomainProvenance {
                source: "book:q".to_string(),
                source_hash: "hash-q".to_string(),
                kind: "library".to_string(),
                locator: "lines:1-9".to_string(),
                license: String::new(),
            }],
        };
        let receipts = build_conflict_receipts(
            &[],
            &[],
            &BTreeMap::new(),
            &terms,
            &fingerprints,
            &[candidate],
        );
        assert!(receipts.iter().any(|receipt| {
            receipt.kind == "term_kind_conflict"
                && receipt.subject == "function"
                && receipt.witness.contains("type=d2")
        }));
        assert!(receipts.iter().any(|receipt| {
            receipt.kind == "alias_collision"
                && receipt.subject == "colour"
                && receipt.witness.contains("color|colour")
        }));
        assert!(receipts.iter().any(|receipt| {
            receipt.kind == "claim_contradiction"
                && receipt.subject == "claim(alpha)"
                && receipt.witness.contains("contradiction:")
        }));
        assert!(receipts.iter().any(|receipt| {
            receipt.kind == "rule_contradiction" && receipt.subject == "holds(?x) :- base(?x)"
        }));
        assert!(receipts.iter().any(|receipt| {
            receipt.kind == "candidate_conflict"
                && receipt.subject == "conflicted"
                && receipt.action == "quarantine"
                && receipt.candidates == vec!["candidate_q".to_string()]
        }));
    }

    fn domain_span_placeholder(domain: &str) -> ClaimSpan {
        ClaimSpan {
            source: format!("book:{domain}"),
            source_hash: format!("hash-{domain}"),
            locator: "line:7".to_string(),
            domain_id: domain.to_string(),
        }
    }

    #[test]
    fn candidate_contradiction_detects_opposite_rule_polarity() {
        let dir = scratch("candidate-contradiction");
        let seed = "AtmosphericPhenomenon requires a sky that is wet.\n";
        let prose = "Sky is an atmospheric phenomenon.\nIf the sky is dark, then the sky is wet.\nThe sky is dark.\nFor example, if the sky is blue, then the sky is warm.\n";
        let models = dir.join("models");
        train_text(&dir, &models, &[("seed.md", seed), ("prose.md", prose)]);
        let model = load_domain_model(&models).unwrap().unwrap();
        let existing = &model.candidates[0];
        let mut candidate = existing.clone();
        candidate.laws = vec![DomainLaw {
            name: "contradicts".to_string(),
            formula: "not_classified_as(sky, wet) :- classified_as(sky, dark).".to_string(),
            kind: "rule".to_string(),
        }];
        let reason = candidate_contradiction(&model, &candidate)
            .expect("opposite rule should contradict the active rule conclusion");
        assert!(
            reason.starts_with("counterexample:contradiction:classified_as(sky, wet)"),
            "{reason}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn blessed_seed_sources_are_processed_before_curiosity_ordered_library() {
        let dir = scratch("blessed-order");
        let models = dir.join("models");
        let file = dir.join("zcalc.md");
        let text = "Zcalc is an algebraic structure.\nZcalc has a carrier that is a vector space.\nZcalc has a quadratic form.\nRule: structured(?x) :- kind(?x, algebraic_structure).\n";
        fs::write(&file, text).unwrap();
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../domains");
        let catalog = base.join("catalog.json");
        let mut keys = Vec::new();
        let report = train_domains_with_seeds_progress(
            &models,
            vec![TrainInput {
                key: "library:zcalc.md".to_string(),
                path: file,
                kind: "library".to_string(),
                content: Ok(text.to_string()),
            }],
            None,
            Some(&catalog),
            &mut |event| {
                if let DomainTrainEvent::SourceStarted { key, .. } = event {
                    keys.push(key);
                }
            },
        )
        .unwrap();
        assert!(
            keys.first().is_some_and(|key| key.starts_with("blessed:")),
            "{keys:?}"
        );
        assert_eq!(report.blessed_packs, 7, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn domain_mirror_report_declares_law_scope_falsifier_and_retracted_omissions() {
        let dir = scratch("mirror-report");
        let models = dir.join("models");
        let seed = "AlgebraicStructure requires a carrier that is a vector space.\nAlgebraicStructure requires a quadratic form.\n";
        let clifford = "Clifford algebra is an algebraic structure.\nClifford algebra has a carrier that is a vector space.\nClifford algebra has a quadratic form.\nRule: structured(?x) :- kind(?x, algebraic_structure), has_component(?x, ?c).\nproduct(v, v) = q(v)\n";
        let report = train_text(
            &dir,
            &models,
            &[("seed.md", seed), ("clifford.md", clifford)],
        );
        assert_eq!(report.promoted, 1, "{report:?}");
        let mut model = load_domain_model(&models).unwrap().unwrap();
        let mirror = model.mirror_report();
        assert!(!mirror.active_domains.is_empty());
        assert!(!mirror.laws.is_empty());
        assert!(
            mirror
                .laws
                .iter()
                .all(|law| !law.scope.is_empty() && !law.falsifier.is_empty())
        );
        assert!(
            mirror
                .revision_triggers
                .iter()
                .any(|trigger| trigger.contains("conflicting") || trigger.contains("revises"))
        );
        let answered = model.answer_question("what is Clifford algebra?");
        let DomainAnswer::Answered { json, .. } = answered else {
            panic!("expected answer: {answered:?}");
        };
        assert!(
            json["answer"]["scope"]
                .as_array()
                .is_some_and(|items| !items.is_empty())
        );
        assert!(
            json["answer"]["revision_triggers"]
                .as_array()
                .is_some_and(|items| !items.is_empty())
        );
        let id = model.domains[0].id.clone();
        model.retract(&id, "counterexample").unwrap();
        let retracted_mirror = model.mirror_report();
        assert!(
            retracted_mirror
                .omissions
                .iter()
                .any(|omission| omission.contains("retracted domain") && omission.contains(&id))
        );
        let after_retract = model.answer_question("what is Clifford algebra?");
        assert!(
            matches!(after_retract, DomainAnswer::Unmatched),
            "retraction must remove the answer: {after_retract:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
