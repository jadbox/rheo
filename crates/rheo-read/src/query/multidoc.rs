//! Multi-document scope: fold per-document typed answers with one quantifier.
//!
//! This is a host-level fold, not a new logic. Each document is answered by the
//! ordinary reader; the fold turns those answers into `Exists` or `Forall`.
//! A negative is a fact about the searched scope, never about the world:
//! an empty scope, an unindexed member, or a malformed question is `Unknown`.

use super::Outcome;
use super::reply::Verdict;
use super::reply_with_text;
use crate::graph::GraphReport;
use crate::index::IndexReport;
use crate::wordnet::WordNet;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantifier {
    Any,
    All,
}

impl Quantifier {
    pub fn label(self) -> &'static str {
        match self {
            Quantifier::Any => "any",
            Quantifier::All => "all",
        }
    }
}

/// The scope bound. A scope above either bound refuses rather than silently
/// truncating; the caller checks before building any ledger.
pub const MAX_SCOPE_MEMBERS: usize = 10_000;
pub const MAX_SCOPE_BYTES: u64 = 512 * 1024 * 1024;
/// Display cap; the certificate and JSON keep every witness.
const MAX_DISPLAY_WITNESSES: usize = 5;
/// A term answer is a quote, not a dump: two compact passages are enough to
/// show the evidence, and the count names the rest.
const MAX_TERM_WITNESSES: usize = 2;

pub fn check_scope_bounds(members: usize, bytes: u64) -> Result<(), String> {
    if members > MAX_SCOPE_MEMBERS {
        return Err(format!(
            "the scope has {members} members; the bound is {MAX_SCOPE_MEMBERS}"
        ));
    }
    if bytes > MAX_SCOPE_BYTES {
        return Err(format!(
            "the scope is {bytes} bytes; the bound is {MAX_SCOPE_BYTES}"
        ));
    }
    Ok(())
}

/// One document in a scope. The caller builds the index and graph; the fold
/// never re-indexes and never chooses a document itself.
pub struct ScopedDocument<'a> {
    pub id: String,
    pub text: &'a str,
    pub index: &'a IndexReport,
    pub graph: &'a GraphReport,
    /// False when extraction or indexing failed; the answer is then `Unknown`.
    pub indexed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// A source-attested row: a page and a quote.
    Observed,
    /// A searched page range where no witness was found.
    Coverage,
    /// A branch answer: the assumption is named in the reply.
    Hypothetical,
}

impl Tier {
    pub fn canonical(self) -> plugin_api::Tier {
        match self {
            Tier::Observed => plugin_api::Tier::Observed,
            Tier::Coverage => plugin_api::Tier::Coverage,
            Tier::Hypothetical => plugin_api::Tier::Hypothetical,
        }
    }

    pub fn from_canonical(tier: plugin_api::Tier) -> Option<Self> {
        match tier {
            plugin_api::Tier::Observed => Some(Tier::Observed),
            plugin_api::Tier::Coverage => Some(Tier::Coverage),
            plugin_api::Tier::Hypothetical => Some(Tier::Hypothetical),
            _ => None,
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Self::from_canonical(plugin_api::Tier::from_label(label)?)
    }

    /// Reader scope output keeps its historical Title-case spelling.
    pub fn label(self) -> &'static str {
        self.canonical().title()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeWitness {
    pub document: String,
    pub page: usize,
    pub range_end: usize,
    pub sentence: String,
    pub proof: Option<String>,
    pub tier: Tier,
    /// `definition`, `passage`, `mention`, `measurement`, `witness`, or
    /// `coverage`. The fold ranks by this before document order.
    pub kind: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberStatus {
    Witness,
    NoWitness,
    Malformed,
    Unindexed,
}

#[derive(Debug, Clone)]
pub struct ScopeMember {
    pub id: String,
    pub status: MemberStatus,
    pub pages: usize,
    pub witnesses: Vec<ScopeWitness>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ScopeVerdict {
    /// At least one witness, or none when every member is a clean negative.
    Exists {
        witnesses: Vec<ScopeWitness>,
    },
    /// Every member has a witness, or the members that do not.
    Forall {
        counterexamples: Vec<ScopeWitness>,
    },
    /// A document comparison: claims every member shares, and each member's
    /// exclusive claims (a witness cites the document and page it came from).
    Compared {
        shared: usize,
        only: Vec<ScopeWitness>,
        differs: bool,
    },
    Unknown {
        reason: String,
    },
}

#[derive(Debug, Clone)]
pub struct ScopeReply {
    pub question: String,
    pub quantifier: Quantifier,
    pub scope: String,
    pub members: Vec<ScopeMember>,
    pub verdict: ScopeVerdict,
    /// The first positive answer's shape (`definition`, `passage`, `mention`,
    /// `witness`), when there is one.
    pub answer_kind: Option<&'static str>,
    /// The first positive answer's term, when it names one.
    pub answer_term: Option<String>,
    /// The branch assumption, when the fold is over a counterfactual.
    pub assumption: Option<String>,
}

impl ScopeReply {
    /// `(indexed, total)`.
    pub fn coverage(&self) -> (usize, usize) {
        let indexed = self
            .members
            .iter()
            .filter(|member| member.status != MemberStatus::Unindexed)
            .count();
        (indexed, self.members.len())
    }

    pub fn status(&self) -> &'static str {
        match &self.verdict {
            // An empty exists fold is a "no" answer only to a yes/no question,
            // a contradiction check, or a ground-atom branch query. A
            // wh/term/property question with no witness is Unknown, never supported.
            ScopeVerdict::Exists { witnesses }
                if witnesses.is_empty()
                    && !super::is_yes_no_question(&self.question)
                    && self.answer_kind != Some("contradiction")
                    && self.assumption.is_none() =>
            {
                "unknown"
            }
            ScopeVerdict::Exists { .. } | ScopeVerdict::Forall { .. } => "answer",
            ScopeVerdict::Compared { .. } => "answer",
            ScopeVerdict::Unknown { .. } => "unknown",
        }
    }

    pub fn outcome(&self) -> Outcome {
        match self.status() {
            "answer" => Outcome::Answered,
            _ => Outcome::Unknown,
        }
    }

    pub fn reason_code(&self) -> &'static str {
        self.outcome().reason_code()
    }

    pub fn witnesses(&self) -> &[ScopeWitness] {
        match &self.verdict {
            ScopeVerdict::Exists { witnesses } => witnesses,
            ScopeVerdict::Forall { counterexamples } => counterexamples,
            ScopeVerdict::Compared { only, .. } => only,
            ScopeVerdict::Unknown { .. } => &[],
        }
    }

    pub fn json(&self) -> serde_json::Value {
        let members: Vec<serde_json::Value> = self
            .members
            .iter()
            .map(|member| {
                serde_json::json!({
                    "document": member.id,
                    "status": match member.status {
                        MemberStatus::Witness => "witness",
                        MemberStatus::NoWitness => "no_witness",
                        MemberStatus::Malformed => "malformed",
                        MemberStatus::Unindexed => "unindexed",
                    },
                    "pages": member.pages,
                    "reason": member.reason,
                })
            })
            .collect();
        let witnesses: Vec<serde_json::Value> = self
            .witnesses()
            .iter()
            .map(|witness| {
                serde_json::json!({
                    "document": witness.document,
                    "page": witness.page,
                    "range_end": witness.range_end,
                    "sentence": witness.sentence,
                    "proof": witness.proof,
                    "tier": witness.tier.label(),
                    "kind": witness.kind,
                    "support": {
                        "status": "provenance",
                        "detail": "scope witness; no role frame",
                    },
                })
            })
            .collect();
        let verdict = match &self.verdict {
            ScopeVerdict::Exists { witnesses } => serde_json::json!({
                "kind": "exists",
                "witnesses": witnesses.len(),
            }),
            ScopeVerdict::Forall { counterexamples } => serde_json::json!({
                "kind": "forall",
                "counterexamples": counterexamples.len(),
            }),
            ScopeVerdict::Compared {
                shared,
                only,
                differs,
            } => serde_json::json!({
                "kind": "compared",
                "shared": shared,
                "only": only.len(),
                "differs": differs,
            }),
            ScopeVerdict::Unknown { reason } => serde_json::json!({
                "kind": "unknown",
                "reason": reason,
            }),
        };
        serde_json::json!({
            "status": self.status(),
            "outcome": self.outcome().label(),
            "reason_code": self.reason_code(),
            "question": self.question,
            "quantifier": self.quantifier.label(),
            "scope": self.scope,
            "assumption": self.assumption,
            "coverage": {
                "indexed": self.coverage().0,
                "total": self.coverage().1,
            },
            "verdict": verdict,
            "members": members,
            "witnesses": witnesses,
        })
    }
}

impl ScopeReply {
    /// A checkable record of the scope: members, coverage, witnesses, the fold
    /// result, and a state hash. The hash covers the canonical JSON without the
    /// `state_hash` field itself.
    pub fn certificate(&self, selector: &str) -> serde_json::Value {
        let members: Vec<serde_json::Value> = self
            .members
            .iter()
            .map(|member| {
                serde_json::json!({
                    "document": member.id,
                    "status": status_label(member.status),
                    "pages": member.pages,
                    "reason": member.reason,
                    "witnesses": member.witnesses.iter().map(witness_json).collect::<Vec<_>>(),
                })
            })
            .collect();
        let witnesses: Vec<serde_json::Value> = self.witnesses().iter().map(witness_json).collect();
        let verdict = match &self.verdict {
            ScopeVerdict::Exists { witnesses } => serde_json::json!({
                "kind": "exists",
                "witnesses": witnesses.len(),
            }),
            ScopeVerdict::Forall { counterexamples } => serde_json::json!({
                "kind": "forall",
                "counterexamples": counterexamples.len(),
            }),
            ScopeVerdict::Compared {
                shared,
                only,
                differs,
            } => serde_json::json!({
                "kind": "compared",
                "shared": shared,
                "only": only.len(),
                "differs": differs,
            }),
            ScopeVerdict::Unknown { reason } => serde_json::json!({
                "kind": "unknown",
                "reason": reason,
            }),
        };
        let mut certificate = serde_json::json!({
            "version": 1,
            "query": self.question,
            "quantifier": self.quantifier.label(),
            "scope": self.scope,
            "selector": selector,
            "coverage": {"indexed": self.coverage().0, "total": self.coverage().1},
            "members": members,
            "witnesses": witnesses,
            "verdict": verdict,
            "assumption": self.assumption,
        });
        let hash = state_hash(&certificate);
        if let Some(object) = certificate.as_object_mut() {
            object.insert("state_hash".to_string(), serde_json::json!(hash));
        }
        certificate
    }
}

fn status_label(status: MemberStatus) -> &'static str {
    match status {
        MemberStatus::Witness => "witness",
        MemberStatus::NoWitness => "no_witness",
        MemberStatus::Malformed => "malformed",
        MemberStatus::Unindexed => "unindexed",
    }
}

fn witness_json(witness: &ScopeWitness) -> serde_json::Value {
    serde_json::json!({
        "document": witness.document,
        "page": witness.page,
        "range_end": witness.range_end,
        "sentence": witness.sentence,
        "proof": witness.proof,
        "tier": witness.tier.label(),
        "support": {
            "status": "provenance",
            "detail": "scope witness; no role frame",
        },
    })
}

use rheo_effect::collapse_whitespace as flat;

fn canonical(value: &serde_json::Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

fn state_hash(value: &serde_json::Value) -> String {
    let mut value = value.clone();
    if let Some(object) = value.as_object_mut() {
        object.remove("state_hash");
    }
    format!(
        "{:016x}",
        rheo_reason::fnv1a64(canonical(&value).as_bytes())
    )
}

/// Verify a scope certificate without trusting it. The structural checks are
/// always run; when `sources` is provided, every observed witness sentence must
/// occur in its document. A missing member, an unindexed member behind a `no`,
/// or a tampered witness fails.
pub fn verify_certificate(
    certificate: &serde_json::Value,
    sources: Option<&[(String, String)]>,
) -> Result<(), String> {
    let object = certificate
        .as_object()
        .ok_or_else(|| "certificate is not an object".to_string())?;
    if object.get("version").and_then(|value| value.as_u64()) != Some(1) {
        return Err("unsupported certificate version".to_string());
    }
    let declared = object
        .get("state_hash")
        .and_then(|value| value.as_str())
        .ok_or_else(|| "certificate has no state hash".to_string())?;
    let recomputed = state_hash(certificate);
    if declared != recomputed {
        return Err(format!(
            "state hash mismatch: declared {declared}, recomputed {recomputed}"
        ));
    }

    let members = object
        .get("members")
        .and_then(|value| value.as_array())
        .ok_or_else(|| "certificate has no members".to_string())?;
    let mut ids = std::collections::BTreeSet::new();
    for member in members {
        let id = member
            .get("document")
            .and_then(|value| value.as_str())
            .ok_or_else(|| "member has no document".to_string())?;
        if !ids.insert(id.to_string()) {
            return Err(format!("duplicate member `{id}`"));
        }
    }
    let coverage = object
        .get("coverage")
        .and_then(|value| value.as_object())
        .ok_or_else(|| "certificate has no coverage".to_string())?;
    let indexed = coverage
        .get("indexed")
        .and_then(|value| value.as_u64())
        .ok_or_else(|| "coverage has no indexed count".to_string())?;
    let total = coverage
        .get("total")
        .and_then(|value| value.as_u64())
        .ok_or_else(|| "coverage has no total".to_string())?;
    if total as usize != members.len() {
        return Err(format!(
            "coverage total {total} does not match {} members",
            members.len()
        ));
    }
    let indexed_members = members
        .iter()
        .filter(|member| member.get("status").and_then(|value| value.as_str()) != Some("unindexed"))
        .count();
    if indexed as usize != indexed_members {
        return Err(format!(
            "coverage indexed {indexed} does not match {indexed_members} indexed members"
        ));
    }

    let witnesses = object
        .get("witnesses")
        .and_then(|value| value.as_array())
        .ok_or_else(|| "certificate has no witnesses".to_string())?;
    for witness in witnesses {
        let document = witness
            .get("document")
            .and_then(|value| value.as_str())
            .ok_or_else(|| "witness has no document".to_string())?;
        if !ids.contains(document) {
            return Err(format!("witness names missing member `{document}`"));
        }
        let tier = witness
            .get("tier")
            .and_then(|value| value.as_str())
            .unwrap_or(Tier::Observed.label());
        if tier == Tier::Observed.label()
            && let Some(sources) = sources
        {
            let source = sources
                .iter()
                .find(|(id, _)| id == document)
                .ok_or_else(|| format!("source for `{document}` is missing"))?;
            let sentence = witness
                .get("sentence")
                .and_then(|value| value.as_str())
                .ok_or_else(|| "witness has no sentence".to_string())?;
            if !flat(&source.1).contains(&flat(sentence)) {
                return Err(format!(
                    "witness in `{document}` is not in the source: `{sentence}`"
                ));
            }
        }
    }

    let verdict = object
        .get("verdict")
        .and_then(|value| value.as_object())
        .ok_or_else(|| "certificate has no verdict".to_string())?;
    match verdict.get("kind").and_then(|value| value.as_str()) {
        Some("unknown") => Ok(()),
        Some("exists") => {
            let count = verdict
                .get("witnesses")
                .and_then(|value| value.as_u64())
                .unwrap_or(0);
            if count == 0 {
                if members.iter().any(|member| {
                    matches!(
                        member.get("status").and_then(|value| value.as_str()),
                        Some("unindexed") | Some("malformed")
                    )
                }) {
                    return Err("a `no` answer has an unindexed or malformed member".to_string());
                }
            } else if !members.iter().any(|member| {
                member.get("status").and_then(|value| value.as_str()) == Some("witness")
            }) {
                return Err("an `exists` answer has no witness member".to_string());
            }
            Ok(())
        }
        Some("forall") => {
            let counterexamples = verdict
                .get("counterexamples")
                .and_then(|value| value.as_u64())
                .unwrap_or(0);
            let no_witness = members
                .iter()
                .filter(|member| {
                    member.get("status").and_then(|value| value.as_str()) == Some("no_witness")
                })
                .count();
            if counterexamples as usize != no_witness {
                return Err(format!(
                    "`forall` reports {counterexamples} counterexamples but {no_witness} members have no witness"
                ));
            }
            Ok(())
        }
        Some(other) => Err(format!("unknown verdict kind `{other}`")),
        None => Err("verdict has no kind".to_string()),
    }
}

/// A witness document's display name: the file's basename, so a scope
/// answer names books instead of repeating absolute paths per row. The
/// full id stays in the JSON/certificate projections.
fn display_document(id: &str) -> String {
    std::path::Path::new(id)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| id.to_string())
}

/// Title tokens with two conservative morphology aliases: a trailing plural
/// `s` (`poems` -> `poem`) and an alphabetic prefix before a version digit
/// (`HTML5` -> `html`). These only rank an already-attested witness; they
/// never turn a title into evidence or change coverage.
fn title_terms(text: &str) -> std::collections::BTreeSet<String> {
    let mut terms = std::collections::BTreeSet::new();
    for token in text
        .to_lowercase()
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|token| token.len() >= 2)
    {
        terms.insert(token.to_string());
        let alpha: String = token
            .chars()
            .take_while(|ch| ch.is_alphabetic())
            .collect();
        if alpha.len() >= 3 && alpha.len() < token.len() {
            terms.insert(alpha);
        }
        if token.len() > 3
            && token.ends_with('s')
            && !token.ends_with("ss")
            && token.chars().all(|ch| ch.is_alphabetic())
        {
            terms.insert(token[..token.len() - 1].to_string());
        }
    }
    terms
}

impl fmt::Display for ScopeReply {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (indexed, total) = self.coverage();
        if let Some(assumption) = &self.assumption {
            writeln!(formatter, "hypothetical: {assumption}")?;
        }
        match &self.verdict {
            ScopeVerdict::Exists { witnesses }
                if super::is_term_question(&self.question) && witnesses.is_empty() =>
            {
                writeln!(
                    formatter,
                    "unknown: no cited passage in any of {total} documents (coverage {indexed}/{total})"
                )
            }
            ScopeVerdict::Exists { witnesses } if super::is_term_question(&self.question) => {
                // The asked phrase names the answer ("double solution"),
                // not the first positive document's head term ("solution").
                let term =
                    super::question_term(&self.question).or_else(|| self.answer_term.clone());
                let kind = match self.answer_kind.unwrap_or("passage") {
                    "passage" => "passages",
                    "mention" => "mentions",
                    other => other,
                };
                // A definition leads with its definition claims; mentions are
                // counted, not dumped as if they were definitions.
                let mut seen = std::collections::BTreeSet::new();
                let shown: Vec<&ScopeWitness> = if kind == "definition" {
                    witnesses
                        .iter()
                        .filter(|witness| witness.kind == "definition")
                        .filter(|witness| {
                            seen.insert((&witness.document, witness.page, flat(&witness.sentence)))
                        })
                        .collect()
                } else {
                    witnesses
                        .iter()
                        .filter(|witness| {
                            seen.insert((&witness.document, witness.page, flat(&witness.sentence)))
                        })
                        .collect()
                };
                let cited = if kind == "definition" {
                    shown.len()
                } else {
                    witnesses.len()
                };
                match term {
                    Some(term) => writeln!(
                        formatter,
                        "{term} — {kind} ({cited} cited, coverage {indexed}/{total}):"
                    )?,
                    None => writeln!(
                        formatter,
                        "{kind} ({cited} cited, coverage {indexed}/{total}):"
                    )?,
                }
                if kind == "passages" && super::asks_definition(&self.question) {
                    writeln!(formatter)?;
                    writeln!(formatter, "  note: passages, not a definition")?;
                }
                for witness in shown.iter().take(MAX_TERM_WITNESSES) {
                    let quote = if kind == "definition" {
                        flat(&witness.sentence)
                    } else {
                        plugin_api::compact_quote(&witness.sentence)
                    };
                    writeln!(
                        formatter,
                        "  - {} — {} p{} [{}]",
                        quote,
                        display_document(&witness.document),
                        witness.page,
                        witness.tier.label()
                    )?;
                }
                if shown.len() > MAX_TERM_WITNESSES {
                    writeln!(
                        formatter,
                        "  ... {} more cited",
                        shown.len() - MAX_TERM_WITNESSES
                    )?;
                }
                if kind == "definition" {
                    let mentions = witnesses.len() - shown.len();
                    if mentions > 0 {
                        writeln!(formatter)?;
                        writeln!(formatter, "  note: {mentions} passages also mention it")?;
                    }
                }
                Ok(())
            }
            ScopeVerdict::Exists { witnesses }
                if witnesses.is_empty() && self.answer_kind == Some("contradiction") =>
            {
                write!(
                    formatter,
                    "no: no cross-document contradiction in {total} documents (coverage {indexed}/{total})"
                )
            }
            ScopeVerdict::Exists { witnesses }
                if witnesses.is_empty()
                    && (super::is_yes_no_question(&self.question) || self.assumption.is_some()) =>
            {
                write!(
                    formatter,
                    "no: no witness in any of {total} documents (coverage {indexed}/{total})"
                )
            }
            ScopeVerdict::Exists { witnesses } if witnesses.is_empty() => {
                write!(
                    formatter,
                    "unknown: no witness in any of {total} documents (coverage {indexed}/{total})"
                )
            }
            // A term comparison with no attested contrast sentence assembles
            // each side's own attested passage/definition; label the rows as
            // passages, not as a yes/no witness count.
            ScopeVerdict::Exists { witnesses }
                if super::is_term_comparison(&self.question)
                    && self
                        .answer_term
                        .as_deref()
                        .is_some_and(|term| term.contains(" / ")) =>
            {
                let term = self.answer_term.as_deref().unwrap_or("comparison");
                writeln!(formatter, "passages: {term} (coverage {indexed}/{total})")?;
                for witness in witnesses.iter().take(MAX_DISPLAY_WITNESSES) {
                    writeln!(
                        formatter,
                        "  - {} p{} — {} [{}]",
                        display_document(&witness.document),
                        witness.page,
                        super::reply::row_text(&witness.sentence),
                        witness.tier.label()
                    )?;
                }
                if witnesses.len() > MAX_DISPLAY_WITNESSES {
                    writeln!(
                        formatter,
                        "  ... {} more cited",
                        witnesses.len() - MAX_DISPLAY_WITNESSES
                    )?;
                }
                if let Some((left, right)) = super::comparison_terms(&self.question.to_lowercase())
                {
                    writeln!(formatter)?;
                    writeln!(
                        formatter,
                        "note: no attested sentence compares `{left}` and `{right}`; each side's attested definition or passages, not a definition of the difference"
                    )?;
                }
                Ok(())
            }
            ScopeVerdict::Exists { witnesses } => {
                if self.answer_kind == Some("contradiction") {
                    writeln!(
                        formatter,
                        "yes: cross-document contradiction — {} cited span(s) (coverage {indexed}/{total})",
                        witnesses.len()
                    )?;
                } else {
                    writeln!(
                        formatter,
                        "yes: {} witness(es) (coverage {indexed}/{total})",
                        witnesses.len()
                    )?;
                }
                for witness in witnesses.iter().take(MAX_DISPLAY_WITNESSES) {
                    writeln!(
                        formatter,
                        "  - {} p{} — {} [{}]",
                        display_document(&witness.document),
                        witness.page,
                        witness.sentence,
                        witness.tier.label()
                    )?;
                }
                if witnesses.len() > MAX_DISPLAY_WITNESSES {
                    writeln!(
                        formatter,
                        "  ... {} more cited",
                        witnesses.len() - MAX_DISPLAY_WITNESSES
                    )?;
                }
                Ok(())
            }
            ScopeVerdict::Forall { counterexamples } if counterexamples.is_empty() => {
                write!(
                    formatter,
                    "yes: every document has a witness (coverage {indexed}/{total})"
                )
            }
            ScopeVerdict::Forall { counterexamples } => {
                writeln!(
                    formatter,
                    "no: {} counterexample(s) (coverage {indexed}/{total})",
                    counterexamples.len()
                )?;
                for witness in counterexamples.iter().take(MAX_DISPLAY_WITNESSES) {
                    writeln!(
                        formatter,
                        "  - {} p{}–p{} — {} [{}]",
                        display_document(&witness.document),
                        witness.page,
                        witness.range_end,
                        witness.sentence,
                        witness.tier.label()
                    )?;
                }
                if counterexamples.len() > MAX_DISPLAY_WITNESSES {
                    writeln!(
                        formatter,
                        "  ... {} more counterexamples",
                        counterexamples.len() - MAX_DISPLAY_WITNESSES
                    )?;
                }
                Ok(())
            }
            ScopeVerdict::Compared {
                shared, differs, ..
            } => {
                // The header names the compared documents without becoming
                // a wall of paths when the scope is a whole library.
                let documents = if self.members.len() <= 3 {
                    self.members
                        .iter()
                        .map(|member| display_document(&member.id))
                        .collect::<Vec<_>>()
                        .join(" vs ")
                } else {
                    format!(
                        "{} vs {} … and {} more documents",
                        display_document(&self.members[0].id),
                        display_document(&self.members[1].id),
                        self.members.len() - 2
                    )
                };
                writeln!(
                    formatter,
                    "comparison: {documents} (coverage {indexed}/{total})"
                )?;
                writeln!(formatter, "shared: {shared}")?;
                const MAX_DISPLAY_COMPARED_DOCS: usize = 4;
                let mut shown_docs = 0usize;
                let mut omitted_docs = 0usize;
                for member in &self.members {
                    if member.witnesses.is_empty() {
                        continue;
                    }
                    if shown_docs >= MAX_DISPLAY_COMPARED_DOCS {
                        omitted_docs += 1;
                        continue;
                    }
                    shown_docs += 1;
                    writeln!(
                        formatter,
                        "only in {}: {}",
                        display_document(&member.id),
                        member.witnesses.len()
                    )?;
                    for witness in member.witnesses.iter().take(MAX_DISPLAY_WITNESSES) {
                        writeln!(
                            formatter,
                            "  - {} p{} — {}",
                            display_document(&witness.document),
                            witness.page,
                            plugin_api::compact_quote(&witness.sentence)
                        )?;
                    }
                    if member.witnesses.len() > MAX_DISPLAY_WITNESSES {
                        writeln!(
                            formatter,
                            "  ... {} more",
                            member.witnesses.len() - MAX_DISPLAY_WITNESSES
                        )?;
                    }
                }
                if omitted_docs > 0 {
                    writeln!(formatter, "... {omitted_docs} more document(s) omitted")?;
                }
                write!(
                    formatter,
                    "verdict: {}",
                    if *differs { "differs" } else { "same" }
                )
            }
            ScopeVerdict::Unknown { reason } => {
                write!(formatter, "unknown: {reason} (coverage {indexed}/{total})")
            }
        }
    }
}

/// A comparison cue names two documents' difference, not a term question.
/// Cues are whole words: the substring `differ` inside `difference` (or
/// `undifferentiated`) must not, by itself, route a term question here.
pub fn is_document_comparison(question: &str) -> bool {
    question
        .to_lowercase()
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|word| {
            matches!(
                word,
                "differ"
                    | "differs"
                    | "differing"
                    | "difference"
                    | "differences"
                    | "different"
                    | "compare"
                    | "compares"
                    | "compared"
                    | "comparing"
                    | "comparison"
                    | "contradict"
                    | "contradicts"
                    | "contradiction"
                    | "versus"
                    | "vs"
            )
        })
}

/// A question asking whether documents in a scope conflict.
pub fn is_contradiction_question(question: &str) -> bool {
    let lower = question.to_lowercase();
    lower.split(|ch: char| !ch.is_alphanumeric()).any(|word| {
        matches!(
            word,
            "contradict"
                | "contradicts"
                | "contradicting"
                | "contradiction"
                | "contradictions"
                | "conflict"
                | "conflicts"
                | "inconsistent"
                | "inconsistency"
                | "inconsistencies"
                | "disagree"
                | "disagrees"
        )
    })
}

fn contradiction_witness(document: &str, frame: &super::frames::ClauseFrame) -> ScopeWitness {
    ScopeWitness {
        document: document.to_string(),
        page: frame.page,
        range_end: frame.page,
        sentence: frame.sentence.clone(),
        proof: Some(format!("clause:{}", frame.id)),
        tier: Tier::Observed,
        kind: "contradiction",
    }
}

fn frames_conflict(left: &super::frames::ClauseFrame, right: &super::frames::ClauseFrame) -> bool {
    let pack = crate::frame_pack::FramePack::declared();
    let norm = |text: &str| {
        let folded = text
            .to_lowercase()
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        pack.canonical(&folded)
    };
    if norm(&left.subject) != norm(&right.subject) || left.year != right.year {
        return false;
    }
    let left_attribute = left.attribute.as_deref().map(norm);
    let right_attribute = right.attribute.as_deref().map(norm);
    if let (Some(left_attr), Some(right_attr)) = (&left_attribute, &right_attribute) {
        if left_attr != right_attr {
            return false;
        }
        let left_value = norm(&left.object);
        let right_value = norm(&right.object);
        return (left.polarity == right.polarity && left.polarity && left_value != right_value)
            || (left.polarity != right.polarity && left_value == right_value);
    }
    // A shared event/copula predicate is subject + predicate + object; only
    // opposite polarity over the same proposition is a contradiction.
    norm(&left.predicate) == norm(&right.predicate)
        && norm(&left.object) == norm(&right.object)
        && left.polarity != right.polarity
}

fn cross_document_contradictions(
    question: &str,
    documents: &[ScopedDocument<'_>],
    quantifier: Quantifier,
    scope: &str,
    wordnet: &WordNet,
) -> ScopeReply {
    let unknown = |reason: String, members: Vec<ScopeMember>| ScopeReply {
        question: question.to_string(),
        quantifier,
        scope: scope.to_string(),
        members,
        verdict: ScopeVerdict::Unknown { reason },
        answer_kind: Some("contradiction"),
        answer_term: None,
        assumption: None,
    };
    let members_shell = || {
        documents
            .iter()
            .map(|document| ScopeMember {
                id: document.id.clone(),
                status: if document.indexed {
                    MemberStatus::NoWitness
                } else {
                    MemberStatus::Unindexed
                },
                pages: document.index.pages,
                witnesses: Vec::new(),
                reason: (!document.indexed).then(|| "not indexed".to_string()),
            })
            .collect::<Vec<_>>()
    };
    if let Some(missing) = documents.iter().find(|document| !document.indexed) {
        return unknown(format!("`{}` is not indexed", missing.id), members_shell());
    }
    let frames: Vec<Vec<super::frames::ClauseFrame>> = documents
        .iter()
        .map(|document| super::frames::project_scoped(document.graph, document.text, wordnet))
        .collect();
    if let Some(empty) = frames
        .iter()
        .position(|document_frames| document_frames.is_empty())
    {
        return unknown(
            format!(
                "`{}` has no admitted clause frames; support is incomplete",
                documents[empty].id
            ),
            members_shell(),
        );
    }
    let mut witnesses: Vec<ScopeWitness> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for left in 0..documents.len() {
        for right in left + 1..documents.len() {
            for left_frame in &frames[left] {
                for right_frame in &frames[right] {
                    if !frames_conflict(left_frame, right_frame) {
                        continue;
                    }
                    for (document, frame) in [
                        (documents[left].id.as_str(), left_frame),
                        (documents[right].id.as_str(), right_frame),
                    ] {
                        let witness = contradiction_witness(document, frame);
                        let key = (
                            witness.document.clone(),
                            witness.page,
                            witness.sentence.clone(),
                        );
                        if seen.insert(key) {
                            witnesses.push(witness);
                        }
                    }
                }
            }
        }
    }
    let mut members: Vec<ScopeMember> = documents
        .iter()
        .map(|document| {
            let member_witnesses: Vec<ScopeWitness> = witnesses
                .iter()
                .filter(|witness| witness.document == document.id)
                .cloned()
                .collect();
            let has = !member_witnesses.is_empty();
            ScopeMember {
                id: document.id.clone(),
                status: if has {
                    MemberStatus::Witness
                } else {
                    MemberStatus::NoWitness
                },
                pages: document.index.pages,
                witnesses: member_witnesses,
                reason: (!has).then(|| "no cross-document contradiction".to_string()),
            }
        })
        .collect();
    // Every pair is checked; the fold returns all conflicting spans so both
    // sides are cited. The quantifier marks whether every member participates.
    if quantifier == Quantifier::All {
        let missing: Vec<ScopeWitness> = members
            .iter()
            .filter(|member| member.status != MemberStatus::Witness)
            .map(|member| coverage_witness(&member.id, member.pages))
            .collect();
        if !missing.is_empty() {
            members.retain(|_| true);
            return ScopeReply {
                question: question.to_string(),
                quantifier,
                scope: scope.to_string(),
                members,
                verdict: ScopeVerdict::Forall {
                    counterexamples: missing,
                },
                answer_kind: Some("contradiction"),
                answer_term: None,
                assumption: None,
            };
        }
    }
    ScopeReply {
        question: question.to_string(),
        quantifier,
        scope: scope.to_string(),
        members,
        verdict: ScopeVerdict::Exists { witnesses },
        answer_kind: Some("contradiction"),
        answer_term: None,
        assumption: None,
    }
}

/// Compare two or more documents by their admitted claims. A claim's identity
/// is `(subject, verb, object)`; `shared` is the count present in every
/// document, and each member's witnesses are its exclusive claims, citing the
/// document and page they came from. An unindexed member refuses by name.
pub fn compare_documents(
    question: &str,
    documents: &[ScopedDocument<'_>],
    scope: &str,
) -> ScopeReply {
    if documents.len() < 2 {
        return ScopeReply {
            question: question.to_string(),
            quantifier: Quantifier::Any,
            scope: scope.to_string(),
            members: Vec::new(),
            verdict: ScopeVerdict::Unknown {
                reason: "a comparison needs at least two documents".to_string(),
            },
            answer_kind: None,
            answer_term: None,
            assumption: None,
        };
    }
    if let Some(missing) = documents.iter().find(|document| !document.indexed) {
        return ScopeReply {
            question: question.to_string(),
            quantifier: Quantifier::Any,
            scope: scope.to_string(),
            members: documents
                .iter()
                .map(|document| ScopeMember {
                    id: document.id.clone(),
                    status: if document.indexed {
                        MemberStatus::NoWitness
                    } else {
                        MemberStatus::Unindexed
                    },
                    pages: document.index.pages,
                    witnesses: Vec::new(),
                    reason: (!document.indexed).then(|| "not indexed".to_string()),
                })
                .collect(),
            verdict: ScopeVerdict::Unknown {
                reason: format!("`{}` is not indexed", missing.id),
            },
            answer_kind: None,
            answer_term: None,
            assumption: None,
        };
    }
    // Per document, the first page that states each claim.
    let claims: Vec<BTreeMap<String, &crate::graph::ClaimRow>> = documents
        .iter()
        .map(|document| {
            let mut map = BTreeMap::new();
            for claim in &document.graph.claims {
                if claim.status != "admitted" {
                    continue;
                }
                let key = claim_key(claim);
                map.entry(key).or_insert(claim);
            }
            map
        })
        .collect();
    let shared = claims
        .first()
        .map(|first| {
            first
                .keys()
                .filter(|key| claims.iter().all(|map| map.contains_key(*key)))
                .count()
        })
        .unwrap_or(0);
    let mut only = Vec::new();
    let mut members = Vec::new();
    for (index, document) in documents.iter().enumerate() {
        let witnesses: Vec<ScopeWitness> = claims[index]
            .iter()
            .filter(|(key, _)| {
                claims
                    .iter()
                    .enumerate()
                    .any(|(other, map)| other != index && !map.contains_key(*key))
            })
            .map(|(_, claim)| ScopeWitness {
                document: document.id.clone(),
                page: claim.page,
                range_end: claim.page,
                sentence: claim.clause.clone(),
                proof: None,
                tier: Tier::Observed,
                kind: "claim",
            })
            .collect();
        let exists = !witnesses.is_empty();
        only.extend(witnesses.iter().cloned());
        members.push(ScopeMember {
            id: document.id.clone(),
            status: if exists {
                MemberStatus::Witness
            } else {
                MemberStatus::NoWitness
            },
            pages: document.index.pages,
            witnesses,
            reason: None,
        });
    }
    let differs = !only.is_empty();
    ScopeReply {
        question: question.to_string(),
        quantifier: Quantifier::Any,
        scope: scope.to_string(),
        members,
        verdict: ScopeVerdict::Compared {
            shared,
            only,
            differs,
        },
        answer_kind: Some("comparison"),
        answer_term: None,
        assumption: None,
    }
}

/// A claim's identity across documents: its subject, verb, and object,
/// lowercased with whitespace collapsed. The page and sentence are provenance,
/// not identity.
fn claim_key(claim: &crate::graph::ClaimRow) -> String {
    [&claim.subject, &claim.verb, &claim.object]
        .iter()
        .map(|part| {
            part.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

/// A term comparison over a scope: only documents attesting a contrast
/// sentence (both terms in one sentence, the joint note `term_comparison`
/// stamps) contribute witnesses; every other document is a clean negative.
/// No joint sentence anywhere refuses by name rather than assembling
/// per-side substring passages from irrelevant documents.
fn term_comparison_scope(
    question: &str,
    lower: &str,
    left: &str,
    right: &str,
    documents: &[ScopedDocument<'_>],
    quantifier: Quantifier,
    scope: &str,
) -> ScopeReply {
    let mut members: Vec<ScopeMember> = Vec::new();
    let mut positives: Vec<ScopeWitness> = Vec::new();
    let mut answer_term = None;
    let mut fallbacks: Vec<(usize, super::reply::Reply)> = Vec::new();
    for (index, document) in documents.iter().enumerate() {
        if !document.indexed {
            members.push(ScopeMember {
                id: document.id.clone(),
                status: MemberStatus::Unindexed,
                pages: document.index.pages,
                witnesses: Vec::new(),
                reason: Some("not indexed".to_string()),
            });
            continue;
        }
        // No field report on the first pass: the joint scan and the
        // headword/passage fallback need none, and building one per scoped
        // document dominated the scope fold's cost.
        let reply = super::term_comparison(question, lower, Some(document.text), None).ok();
        let is_joint = reply.as_ref().is_some_and(|reply| {
            reply
                .notes
                .iter()
                .any(|note| note.starts_with("a contrast between"))
        });
        match (reply, is_joint) {
            (Some(reply), true) => {
                let witnesses = reply_witnesses(&document.id, &reply.verdict);
                if witnesses.is_empty() {
                    members.push(ScopeMember {
                        id: document.id.clone(),
                        status: MemberStatus::NoWitness,
                        pages: document.index.pages,
                        witnesses: Vec::new(),
                        reason: Some("no attested contrast sentence".to_string()),
                    });
                } else {
                    if answer_term.is_none()
                        && let Verdict::Passages { term, .. } = &reply.verdict
                    {
                        answer_term = Some(term.clone());
                    }
                    positives.extend(witnesses.iter().cloned());
                    members.push(ScopeMember {
                        id: document.id.clone(),
                        status: MemberStatus::Witness,
                        pages: document.index.pages,
                        witnesses,
                        reason: None,
                    });
                }
            }
            (Some(reply), false) => {
                fallbacks.push((index, reply));
                members.push(ScopeMember {
                    id: document.id.clone(),
                    status: MemberStatus::NoWitness,
                    pages: document.index.pages,
                    witnesses: Vec::new(),
                    reason: Some("no attested contrast sentence".to_string()),
                });
            }
            (None, _) => {
                members.push(ScopeMember {
                    id: document.id.clone(),
                    status: MemberStatus::NoWitness,
                    pages: document.index.pages,
                    witnesses: Vec::new(),
                    reason: Some("no attested contrast sentence".to_string()),
                });
            }
        }
    }
    // No attested contrast anywhere: each side's own definition, from the
    // first scoped document attesting it — the same juxtaposition the
    // single-document fallback makes, without aggregating every book's
    // per-side passages.
    let mut unattested: Vec<&str> = Vec::new();
    if positives.is_empty() {
        let mut side_witnesses: Vec<ScopeWitness> = Vec::new();
        for side in [left, right] {
            let term = ["the ", "a ", "an "]
                .iter()
                .find_map(|article| side.strip_prefix(article))
                .unwrap_or(side)
                .trim();
            // Only a row that is about the side counts: term-headed (its
            // entry) or term as clause subject. A fallback passage row
            // labelled with the term can be a substring accident in an
            // unrelated book (`liver` in `delivered`).
            let folded_term = super::fold_separators(&super::fold_apostrophes(term));
            let about_side = |sentence: &str| {
                let lower = super::fold_separators(&super::fold_apostrophes(sentence));
                lower.starts_with(&folded_term) || super::subject_clause(&lower, &folded_term)
            };
            let mut found: Option<(usize, ScopeWitness)> = None;
            for (member_at, reply) in &fallbacks {
                if let Verdict::Passages { rows, .. } = &reply.verdict
                    && let Some(row) = rows
                        .iter()
                        .find(|row| row.label == term && about_side(&row.sentence))
                {
                    found = Some((
                        *member_at,
                        ScopeWitness {
                            document: documents[*member_at].id.clone(),
                            page: row.page,
                            range_end: row.page,
                            sentence: row.sentence.clone(),
                            proof: None,
                            tier: Tier::Observed,
                            kind: "passage",
                        },
                    ));
                    break;
                }
            }
            match found {
                Some((at, witness)) => {
                    members[at].witnesses.push(witness.clone());
                    members[at].status = MemberStatus::Witness;
                    members[at].reason = None;
                    side_witnesses.push(witness);
                }
                None => unattested.push(side),
            }
        }
        if unattested.is_empty() {
            if answer_term.is_none() {
                answer_term = Some(format!("{left} / {right}"));
            }
            positives = side_witnesses;
        }
    }
    // A side no fallback attested may still have a definition candidate:
    // build field reports only for those sides, only until each is found.
    if !unattested.is_empty() {
        let mut still: Vec<&str> = Vec::new();
        for side in unattested.iter().copied() {
            let term = ["the ", "a ", "an "]
                .iter()
                .find_map(|article| side.strip_prefix(article))
                .unwrap_or(side)
                .trim();
            let folded_term = super::fold_separators(&super::fold_apostrophes(term));
            let about_side = |sentence: &str| {
                let lower = super::fold_separators(&super::fold_apostrophes(sentence));
                lower.starts_with(&folded_term) || super::subject_clause(&lower, &folded_term)
            };
            let mut found = false;
            for (at, document) in documents.iter().enumerate() {
                if !document.indexed {
                    continue;
                }
                let field =
                    crate::field::FieldReport::build(document.index, document.graph, document.text);
                let rows = super::comparison_side_rows(document.text, side, Some(&field));
                if let Some(row) = rows
                    .into_iter()
                    .find(|row| row.label == term && about_side(&row.sentence))
                {
                    members[at].witnesses.push(ScopeWitness {
                        document: document.id.clone(),
                        page: row.page,
                        range_end: row.page,
                        sentence: row.sentence.clone(),
                        proof: None,
                        tier: Tier::Observed,
                        kind: "passage",
                    });
                    members[at].status = MemberStatus::Witness;
                    members[at].reason = None;
                    positives.push(ScopeWitness {
                        document: document.id.clone(),
                        page: row.page,
                        range_end: row.page,
                        sentence: row.sentence,
                        proof: None,
                        tier: Tier::Observed,
                        kind: "passage",
                    });
                    found = true;
                    break;
                }
            }
            if !found {
                still.push(side);
            }
        }
        unattested = still;
        if unattested.is_empty() && answer_term.is_none() {
            answer_term = Some(format!("{left} / {right}"));
        }
    }
    let every_indexed_witnessed = members
        .iter()
        .all(|member| member.status == MemberStatus::Witness);
    let verdict = if positives.is_empty() {
        ScopeVerdict::Unknown {
            reason: if unattested.is_empty() {
                format!(
                    "no attested sentence compares `{left}` and `{right}` in any scoped document"
                )
            } else {
                format!(
                    "no attested sentence compares `{left}` and `{right}` in any scoped document; `{}` has no attested definition or passage here",
                    unattested.join("` and `")
                )
            },
        }
    } else if quantifier == Quantifier::All && !every_indexed_witnessed {
        ScopeVerdict::Unknown {
            reason: format!(
                "no attested sentence compares `{left}` and `{right}` in every scoped document"
            ),
        }
    } else {
        ScopeVerdict::Exists {
            witnesses: positives,
        }
    };
    ScopeReply {
        question: question.to_string(),
        quantifier,
        scope: scope.to_string(),
        members,
        verdict,
        answer_kind: Some("passage"),
        answer_term,
        assumption: None,
    }
}

/// Fold one question over the scope. The caller resolves the members; this
/// never ranks, samples, or reads an ambient document.
/// One cross-document identity candidate: the same normalized admitted
/// entity name in two documents, with a witness mention on each side. A
/// candidate is *not* a joining: the entity-precision gold
/// (`entity-identity.tsv`, 65 labelled pairs over Bohm/Hiley/Go/HTML5)
/// measures this generator at 37/65 same-referent precision — below the
/// joining bar — so candidates stay a labelled projection until a tier
/// clears it (L4.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossCandidate {
    pub left_doc: String,
    pub right_doc: String,
    /// The normalized shared name.
    pub name: String,
    pub left_page: usize,
    pub right_page: usize,
    pub left_sentence: String,
    pub right_sentence: String,
    pub left_mentions: usize,
    pub right_mentions: usize,
    /// `acronym` when a majority of mentions on *both* sides spell the name
    /// all-caps — an orthographic class (standards, organizations), measured
    /// 9/9 same-referent on the gold — else `exact`. Only the acronym tier
    /// may join; every other candidate stays labelled a candidate.
    pub tier: &'static str,
}

/// Function words that head admitted "entities" without being referents:
/// discourse markers, scaffolding nouns, and connective adverbs. A closed
/// grammatical class, like the reader's stopwords — never entity names.
const IDENTITY_DISCOURSE: &[&str] = &[
    "again",
    "also",
    "consider",
    "indeed",
    "furthermore",
    "here",
    "let",
    "once",
    "note",
    "finally",
    "essentially",
    "clearly",
    "nevertheless",
    "rather",
    "recall",
    "instead",
    "otherwise",
    "further",
    "generally",
    "typically",
    "ultimately",
    "meanwhile",
    "however",
    "therefore",
    "thus",
    "hence",
    "accordingly",
    "consequently",
    "chapter",
    "contents",
    "introduction",
    "preface",
    "figure",
    "section",
    "page",
    "given",
    "using",
    "having",
    "above",
    "later",
    "leaving",
    "throughout",
    "thereafter",
    "ideally",
    "assuming",
    "adding",
    "close",
    "different",
    "similar",
    "various",
    "first",
    "see",
    "like",
    "everything",
    "nothing",
    "something",
    "according",
    "alternatively",
    "beyond",
    "inside",
    "outside",
    "secondly",
    "summary",
    "table",
    "title",
    "pass",
    "search",
    "set",
    "space",
];

/// A name is proper-looking when at least half its mentions are capitalized
/// away from sentence start (sentence-initial capitals are orthography, not
/// evidence) — the cheapest signal the admission pass leaves behind.
fn capitalized_majority(entity: &crate::index::Entity) -> bool {
    if entity.mentions.is_empty() {
        return false;
    }
    let good = entity
        .mentions
        .iter()
        .filter(|mention| {
            let surface = mention.surface.trim().trim_matches(['\'', '’']);
            surface.chars().next().is_some_and(|ch| ch.is_uppercase())
                && mention.sentence.find(surface).is_some_and(|at| at > 0)
        })
        .count();
    good * 2 >= entity.mentions.len()
}

/// At least half the mentions spell the name all-caps (≥2 letters): the
/// acronym orthographic class. Both sides must hold it for the tier — a
/// one-sided all-caps heading (`home`, `code`) is not a referent.
fn acronym_majority(entity: &crate::index::Entity) -> bool {
    if entity.mentions.is_empty() {
        return false;
    }
    let hits = entity
        .mentions
        .iter()
        .filter(|mention| {
            let letters: String = mention
                .surface
                .trim()
                .trim_matches(['\'', '’'])
                .chars()
                .filter(|ch| ch.is_alphabetic())
                .collect();
            letters.len() >= 2 && letters.chars().all(|ch| ch.is_uppercase())
        })
        .count();
    hits * 2 >= entity.mentions.len()
}

pub fn cross_document_candidates(docs: &[(String, &IndexReport)]) -> Vec<CrossCandidate> {
    let mut by_doc: Vec<BTreeMap<String, &crate::index::Entity>> = Vec::with_capacity(docs.len());
    for (_, index) in docs {
        let mut names: BTreeMap<String, &crate::index::Entity> = BTreeMap::new();
        for entity in &index.entities {
            // The generator's own evidence bar (mentions + capitalization
            // below), independent of the index admission tier: that tier
            // turns WordNet-content proper names (Bohr) into candidates,
            // which is a reader projection choice, not identity evidence.
            if entity.mentions.len() < 2 {
                continue;
            }
            let name = crate::index::normalize(&entity.display);
            if name.chars().count() < 3 || IDENTITY_DISCOURSE.contains(&name.as_str()) {
                continue;
            }
            if !capitalized_majority(entity) {
                continue;
            }
            names.entry(name).or_insert(entity);
        }
        by_doc.push(names);
    }
    let mut out = Vec::new();
    for left in 0..docs.len() {
        for right in left + 1..docs.len() {
            for (name, left_entity) in &by_doc[left] {
                let Some(right_entity) = by_doc[right].get(name) else {
                    continue;
                };
                let (Some(left_mention), Some(right_mention)) =
                    (left_entity.mentions.first(), right_entity.mentions.first())
                else {
                    continue;
                };
                out.push(CrossCandidate {
                    left_doc: docs[left].0.clone(),
                    right_doc: docs[right].0.clone(),
                    name: name.clone(),
                    left_page: left_mention.page,
                    right_page: right_mention.page,
                    left_sentence: left_mention.sentence.clone(),
                    right_sentence: right_mention.sentence.clone(),
                    left_mentions: left_entity.mentions.len(),
                    right_mentions: right_entity.mentions.len(),
                    tier: if acronym_majority(left_entity) && acronym_majority(right_entity) {
                        "acronym"
                    } else {
                        "exact"
                    },
                });
            }
        }
    }
    out
}

/// `which entities appear in multiple documents` and kin: the overlap
/// question the candidate projection answers.
pub fn is_entity_overlap_question(question: &str) -> bool {
    let lower = question.to_lowercase();
    [
        "appear in multiple",
        "appears in multiple",
        "in multiple documents",
        "in both documents",
        "shared entities",
        "entities in common",
        "across documents",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
}

pub fn ask_scope(
    question: &str,
    documents: &[ScopedDocument<'_>],
    quantifier: Quantifier,
    scope: &str,
    wordnet: &WordNet,
) -> ScopeReply {
    if documents.is_empty() {
        return ScopeReply {
            question: question.to_string(),
            quantifier,
            scope: scope.to_string(),
            members: Vec::new(),
            verdict: ScopeVerdict::Unknown {
                reason: format!("the scope `{scope}` is empty"),
            },
            answer_kind: None,
            answer_term: None,
            assumption: None,
        };
    }
    // The entity-overlap question: candidate pairs, labelled as candidates
    // (the gold precision is below the joining bar — see
    // `cross_document_candidates`), never joined answers.
    if documents.len() >= 2 && is_entity_overlap_question(question) {
        let docs: Vec<(String, &IndexReport)> = documents
            .iter()
            .map(|document| (document.id.clone(), document.index))
            .collect();
        let mut candidates = cross_document_candidates(&docs);
        // Strongest evidence first: the projection shows a handful of
        // witnesses, so rank by combined mention count (then name).
        candidates.sort_by(|a, b| {
            (b.left_mentions + b.right_mentions)
                .cmp(&(a.left_mentions + a.right_mentions))
                .then_with(|| a.name.cmp(&b.name))
        });
        let mut witnesses: Vec<ScopeWitness> = Vec::new();
        for candidate in &candidates {
            for (document, page, sentence) in [
                (
                    &candidate.left_doc,
                    candidate.left_page,
                    &candidate.left_sentence,
                ),
                (
                    &candidate.right_doc,
                    candidate.right_page,
                    &candidate.right_sentence,
                ),
            ] {
                witnesses.push(ScopeWitness {
                    document: document.clone(),
                    page,
                    range_end: page,
                    sentence: format!("{} — {}", candidate.name, sentence),
                    proof: None,
                    tier: Tier::Observed,
                    kind: if candidate.tier == "acronym" {
                        "identity"
                    } else {
                        "candidate"
                    },
                });
            }
        }
        let members = documents
            .iter()
            .map(|document| {
                let (status, reason) = if !document.indexed {
                    (MemberStatus::Unindexed, Some("not indexed".to_string()))
                } else if candidates.iter().any(|candidate| {
                    candidate.left_doc == document.id || candidate.right_doc == document.id
                }) {
                    (MemberStatus::Witness, None)
                } else {
                    (
                        MemberStatus::NoWitness,
                        Some("no cross-document entity candidate".to_string()),
                    )
                };
                ScopeMember {
                    id: document.id.clone(),
                    status,
                    pages: document.index.pages,
                    witnesses: Vec::new(),
                    reason,
                }
            })
            .collect();
        return ScopeReply {
            question: question.to_string(),
            quantifier,
            scope: scope.to_string(),
            members,
            verdict: ScopeVerdict::Exists { witnesses },
            answer_kind: Some("candidate"),
            answer_term: None,
            assumption: None,
        };
    }
    // A cross-document contradiction question folds clause frames over the
    // scope: a shared subject and predicate with conflicting polarity or
    // attribute value cites both documents. Missing/unindexed support stays
    // `Unknown`, never last-writer-wins.
    if documents.len() >= 2 && is_contradiction_question(question) {
        return cross_document_contradictions(question, documents, quantifier, scope, wordnet);
    }
    // A term comparison (`difference between the liver and the kidney`)
    // is never a comparison of the scope's documents themselves — however
    // many books the scope holds. Over a scope it aggregates only attested
    // contrast sentences: the per-side fallback passages that answer for a
    // single document match substrings (`liver` in `delivered`) in every
    // irrelevant book, which is not evidence about either term.
    if documents.len() >= 2 {
        let lower = question.to_lowercase();
        if is_document_comparison(question) && super::comparison_terms(&lower).is_none() {
            return compare_documents(question, documents, scope);
        }
        if let Some((left, right)) = super::comparison_terms(&lower) {
            return term_comparison_scope(
                question, &lower, &left, &right, documents, quantifier, scope,
            );
        }
    }

    let mut members = Vec::new();
    let mut positives: Vec<(usize, ScopeWitness)> = Vec::new();
    let mut unknown = None;
    let mut answer_kind = None;
    let mut answer_term = None;

    // A context-qualified definition (`closure in Rust`) is scoped to the
    // sources whose titles name that context when any do. Other documents
    // remain in coverage as clean negatives instead of contributing an
    // unrelated homonym (`closure` in a law book) to the answer.
    let context = super::definition_context(question);
    let context_title_docs: Option<std::collections::BTreeSet<String>> =
        context.as_deref().and_then(|context| {
            let wanted: Vec<String> = crate::reader::tokenize(context)
                .into_iter()
                .filter(|token| token.len() >= 2 && !crate::reader::stopword(token))
                .collect();
            if wanted.is_empty() {
                return None;
            }
            let matches: std::collections::BTreeSet<String> = documents
                .iter()
                .filter(|document| {
                    let stem = std::path::Path::new(&document.id)
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or(&document.id);
                    let title: std::collections::BTreeSet<String> = stem
                        .to_lowercase()
                        .split(|ch: char| !ch.is_alphanumeric())
                        .filter(|token| !token.is_empty())
                        .map(str::to_string)
                        .collect();
                    wanted.iter().all(|token| title.contains(token))
                })
                .map(|document| document.id.clone())
                .collect();
            (!matches.is_empty()).then_some(matches)
        });

    // Per-document outcomes are independent (each query reads one book's
    // index/graph/text), so the fold parallelizes over documents and is
    // then folded in document order: members, first-wins kind/term, and
    // the first unknown reason are identical at any thread count.
    struct DocOutcome {
        member: ScopeMember,
        witnesses: Vec<ScopeWitness>,
        kind: Option<&'static str>,
        term: Option<String>,
        unknown: Option<String>,
    }
    let doc_outcome = |document: &ScopedDocument<'_>| -> DocOutcome {
        let no_witness = |status, reason: String| DocOutcome {
            member: ScopeMember {
                id: document.id.clone(),
                status,
                pages: document.index.pages,
                witnesses: Vec::new(),
                reason: Some(reason),
            },
            witnesses: Vec::new(),
            kind: None,
            term: None,
            unknown: None,
        };
        if !document.indexed {
            let mut outcome = no_witness(MemberStatus::Unindexed, "not indexed".to_string());
            outcome.unknown = Some(format!("`{}` is not indexed", document.id));
            return outcome;
        }
        if let Some(allowed) = &context_title_docs
            && !allowed.contains(&document.id)
        {
            return no_witness(
                MemberStatus::NoWitness,
                format!(
                    "outside the requested context `{}`",
                    context.as_deref().unwrap_or_default()
                ),
            );
        }
        match reply_with_text(
            question,
            document.index,
            document.graph,
            wordnet,
            None,
            Some(document.text),
        ) {
            Ok(reply) => match &reply.verdict {
                Verdict::Unknown(reason) => no_witness(MemberStatus::NoWitness, reason.clone()),
                Verdict::Refused(reason) if is_local_absence(reason) => {
                    no_witness(MemberStatus::NoWitness, reason.clone())
                }
                Verdict::Refused(reason) => {
                    let mut outcome = no_witness(MemberStatus::Malformed, reason.clone());
                    outcome.unknown =
                        Some(format!("`{}` refuses the question: {reason}", document.id));
                    outcome
                }
                verdict => {
                    let witnesses = reply_witnesses(&document.id, verdict);
                    if witnesses.is_empty() {
                        let mut outcome = no_witness(
                            MemberStatus::Malformed,
                            "the answer is not a per-document witness".to_string(),
                        );
                        outcome.unknown =
                            Some(format!("`{}` has no per-document witness", document.id));
                        outcome
                    } else {
                        let kind = match &reply.verdict {
                            Verdict::Definition { .. } => Some("definition"),
                            Verdict::Passages { .. } => Some("passage"),
                            Verdict::Entities { .. } => Some("mention"),
                            Verdict::Witness(_) | Verdict::Witnesses(_) => Some("witness"),
                            Verdict::Known(_) => Some("mention"),
                            Verdict::Measurement { .. } => Some("measurement"),
                            Verdict::First { .. } => Some("first"),
                            Verdict::Count { .. } => Some("count"),
                            Verdict::Threshold { .. } => Some("threshold"),
                            _ => None,
                        };
                        let term = match &reply.verdict {
                            Verdict::Definition { term, .. } | Verdict::Passages { term, .. } => {
                                Some(term.clone())
                            }
                            Verdict::Entities { rows, .. } => {
                                rows.first().map(|row| row.label.clone())
                            }
                            Verdict::Known(view) => Some(view.label.clone()),
                            _ => None,
                        };
                        DocOutcome {
                            member: ScopeMember {
                                id: document.id.clone(),
                                status: MemberStatus::Witness,
                                pages: document.index.pages,
                                witnesses: witnesses.clone(),
                                reason: None,
                            },
                            witnesses,
                            kind,
                            term,
                            unknown: None,
                        }
                    }
                }
            },
            Err(reason) if is_local_absence(&reason) => no_witness(MemberStatus::NoWitness, reason),
            Err(reason) => {
                let mut outcome = no_witness(MemberStatus::Malformed, reason.clone());
                outcome.unknown = Some(format!("`{}`: {reason}", document.id));
                outcome
            }
        }
    };
    let threads = rheo_effect::max_threads();
    let mut outcomes: Vec<DocOutcome> = Vec::with_capacity(documents.len());
    if threads <= 1 || documents.len() < 8 {
        for document in documents {
            outcomes.push(doc_outcome(document));
        }
    } else {
        // Dynamic per-document scheduling keeps large and small books balanced
        // (static chunks can put two large books in one worker), while the
        // collected `(index, outcome)` pairs restore document order before
        // the fold. The result is identical at any thread count.
        let next = std::sync::atomic::AtomicUsize::new(0);
        let results = Mutex::new(Vec::with_capacity(documents.len()));
        let workers = threads.min(documents.len());
        std::thread::scope(|scope| {
            for _ in 0..workers {
                let next = &next;
                let results = &results;
                let doc_outcome = &doc_outcome;
                scope.spawn(move || {
                    loop {
                        let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(document) = documents.get(index) else {
                            break;
                        };
                        let outcome = doc_outcome(document);
                        results
                            .lock()
                            .unwrap_or_else(|error| error.into_inner())
                            .push((index, outcome));
                    }
                });
            }
        });
        let mut collected = results
            .into_inner()
            .unwrap_or_else(|error| error.into_inner());
        collected.sort_by_key(|(index, _)| *index);
        outcomes.extend(collected.into_iter().map(|(_, outcome)| outcome));
    }
    for outcome in outcomes {
        if answer_kind.is_none() {
            answer_kind = outcome.kind;
        }
        if answer_term.is_none() {
            answer_term = outcome.term.clone();
        }
        positives.extend(outcome.witnesses.iter().cloned().enumerate());
        members.push(outcome.member);
        if unknown.is_none() {
            unknown = outcome.unknown.clone();
        }
    }

    // Term passages lead, strongest first: a contiguous phrase match
    // ("double solution") outranks every token scattered through a
    // sentence ("Solution … double in size" in a calculus book), which
    // outranks head-only coincidences from other books.
    let wanted: Vec<String> = crate::reader::tokenize(&question.to_lowercase())
        .into_iter()
        .filter(|token| token.len() >= 3 && !crate::reader::stopword(token))
        .collect();
    let term_tier = |sentence: &str| -> u8 {
        let lower = sentence.to_lowercase();
        let tokens: Vec<&str> = lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|token| !token.is_empty())
            .collect();
        if wanted.len() >= 2
            && tokens
                .windows(wanted.len())
                .any(|window| window == wanted.as_slice())
        {
            return 2;
        }
        let present: std::collections::BTreeSet<&str> = tokens.into_iter().collect();
        if wanted.iter().all(|token| present.contains(token.as_str())) {
            1
        } else {
            0
        }
    };
    // A source whose title names the question's term is the context the
    // question is asking in: `what is Rust?` prefers the Rust book over a
    // dictionary's coating entry, and `what is a closure in Rust?` prefers
    // the Rust book's passages over unrelated books that happen to mention
    // `closure`. Title evidence ranks before sentence overlap and witness
    // kind, but never changes coverage or invents a witness.
    let title_tokens: Vec<String> = crate::reader::tokenize(&question.to_lowercase())
        .into_iter()
        .filter(|token| token.len() >= 2 && !crate::reader::stopword(token))
        .filter(|token| {
            !matches!(
                token.as_str(),
                "who"
                    | "whose"
                    | "whom"
                    | "why"
                    | "tell"
                    | "about"
                    | "define"
                    | "explain"
                    | "compare"
                    | "difference"
                    | "between"
                    | "like"
                    | "definition"
                    | "meaning"
                    | "means"
                    | "term"
            )
        })
        .collect();
    let mut title_hits_by_doc: BTreeMap<String, usize> = BTreeMap::new();
    for (_, witness) in &positives {
        title_hits_by_doc
            .entry(witness.document.clone())
            .or_insert_with(|| {
                let stem = std::path::Path::new(&witness.document)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or(&witness.document);
                let title = title_terms(stem);
                let matched = title_tokens
                    .iter()
                    .filter(|token| title_terms(token).iter().any(|alias| title.contains(alias)))
                    .count();
                // The whole question term must appear in the title; one
                // generic token (`system` in a philosophy title) is not the
                // source's subject.
                if matched == title_tokens.len() && matched > 0 {
                    matched
                } else {
                    0
                }
            });
    }
    positives.sort_by(|(left_order, left), (right_order, right)| {
        let title_hits = |witness: &ScopeWitness| -> usize {
            title_hits_by_doc
                .get(&witness.document)
                .copied()
                .unwrap_or(0)
        };
        title_hits(right)
            .cmp(&title_hits(left))
            .then_with(|| term_tier(&right.sentence).cmp(&term_tier(&left.sentence)))
            .then_with(|| kind_rank(left.kind).cmp(&kind_rank(right.kind)))
            .then_with(|| {
                witness_quality_tier(&title_tokens, &right.sentence)
                    .cmp(&witness_quality_tier(&title_tokens, &left.sentence))
            })
            .then_with(|| left.document.cmp(&right.document))
            .then_with(|| left_order.cmp(right_order))
            .then_with(|| left.page.cmp(&right.page))
    });
    if let Some((_, first)) = positives.first() {
        answer_kind = Some(first.kind);
    }
    let positives: Vec<ScopeWitness> = positives.into_iter().map(|(_, witness)| witness).collect();
    let verdict = if let Some(reason) = unknown {
        ScopeVerdict::Unknown { reason }
    } else {
        match quantifier {
            Quantifier::Any => ScopeVerdict::Exists {
                witnesses: positives,
            },
            Quantifier::All => {
                let counterexamples = members
                    .iter()
                    .filter(|member| member.status == MemberStatus::NoWitness)
                    .map(|member| coverage_witness(&member.id, member.pages))
                    .collect();
                ScopeVerdict::Forall { counterexamples }
            }
        }
    };

    ScopeReply {
        question: question.to_string(),
        quantifier,
        scope: scope.to_string(),
        members,
        verdict,
        answer_kind,
        answer_term,
        assumption: None,
    }
}

/// Fold a ground query over a branch of every member. Every derived witness is
/// `Hypothetical`; the assumption is named in the reply. The branch is built
/// per document, never shared across documents.
pub fn ask_scope_branch(
    query: &str,
    documents: &[ScopedDocument<'_>],
    quantifier: Quantifier,
    retract: &str,
    scope: &str,
) -> ScopeReply {
    let Ok(query_atom) = ground_atom(query) else {
        return ScopeReply {
            question: query.to_string(),
            quantifier,
            scope: scope.to_string(),
            members: Vec::new(),
            verdict: ScopeVerdict::Unknown {
                reason: format!("`{query}` is not a ground atom"),
            },
            answer_kind: None,
            answer_term: None,
            assumption: Some(retract.to_string()),
        };
    };
    if documents.is_empty() {
        return ScopeReply {
            question: query.to_string(),
            quantifier,
            scope: scope.to_string(),
            members: Vec::new(),
            verdict: ScopeVerdict::Unknown {
                reason: format!("the scope `{scope}` is empty"),
            },
            answer_kind: None,
            answer_term: None,
            assumption: Some(retract.to_string()),
        };
    }

    let mut members = Vec::new();
    let mut positives = Vec::new();
    let mut unknown = None;
    for document in documents {
        if !document.indexed {
            members.push(ScopeMember {
                id: document.id.clone(),
                status: MemberStatus::Unindexed,
                pages: document.index.pages,
                witnesses: Vec::new(),
                reason: Some("not indexed".to_string()),
            });
            unknown.get_or_insert_with(|| format!("`{}` is not indexed", document.id));
            continue;
        }
        match crate::branch::branch_knowledge(document.graph, retract) {
            Ok(branch) => match branch.answer(&query_atom) {
                rheo_reason::Answer::Proven { .. } => {
                    let witness = atom_witness(document, &query_atom);
                    positives.push(witness.clone());
                    members.push(ScopeMember {
                        id: document.id.clone(),
                        status: MemberStatus::Witness,
                        pages: document.index.pages,
                        witnesses: vec![witness],
                        reason: None,
                    });
                }
                rheo_reason::Answer::Unknown { .. } => {
                    members.push(ScopeMember {
                        id: document.id.clone(),
                        status: MemberStatus::NoWitness,
                        pages: document.index.pages,
                        witnesses: Vec::new(),
                        reason: Some("no proof in the branch".to_string()),
                    });
                }
                rheo_reason::Answer::Contradiction { .. } => {
                    members.push(ScopeMember {
                        id: document.id.clone(),
                        status: MemberStatus::Malformed,
                        pages: document.index.pages,
                        witnesses: Vec::new(),
                        reason: Some("contradiction in the branch".to_string()),
                    });
                    unknown.get_or_insert_with(|| {
                        format!("`{}` contradicts the query in the branch", document.id)
                    });
                }
            },
            Err(reason) => {
                members.push(ScopeMember {
                    id: document.id.clone(),
                    status: MemberStatus::Malformed,
                    pages: document.index.pages,
                    witnesses: Vec::new(),
                    reason: Some(reason.clone()),
                });
                unknown.get_or_insert_with(|| format!("`{}`: {reason}", document.id));
            }
        }
    }

    let verdict = if let Some(reason) = unknown {
        ScopeVerdict::Unknown { reason }
    } else {
        match quantifier {
            Quantifier::Any => ScopeVerdict::Exists {
                witnesses: positives,
            },
            Quantifier::All => {
                let counterexamples = members
                    .iter()
                    .filter(|member| member.status == MemberStatus::NoWitness)
                    .map(|member| coverage_witness(&member.id, member.pages))
                    .collect();
                ScopeVerdict::Forall { counterexamples }
            }
        }
    };

    ScopeReply {
        question: query.to_string(),
        quantifier,
        scope: scope.to_string(),
        members,
        verdict,
        answer_kind: None,
        answer_term: None,
        assumption: Some(retract.to_string()),
    }
}

fn atom_witness(document: &ScopedDocument<'_>, atom: &rheo_reason::GroundAtom) -> ScopeWitness {
    if let Some(event) = atom
        .args
        .first()
        .and_then(|id| document.graph.events.iter().find(|event| &event.id == id))
    {
        return ScopeWitness {
            document: document.id.clone(),
            page: event.page,
            range_end: event.page,
            sentence: event.sentence.clone(),
            proof: Some(atom.key()),
            tier: Tier::Hypothetical,
            kind: "witness",
        };
    }
    ScopeWitness {
        document: document.id.clone(),
        page: 1,
        range_end: document.index.pages,
        sentence: atom.key(),
        proof: Some(atom.key()),
        tier: Tier::Hypothetical,
        kind: "witness",
    }
}

fn ground_atom(text: &str) -> Result<rheo_reason::GroundAtom, String> {
    let atom = rheo_reason::parse_atom(text).map_err(|error| format!("`{text}`: {error}"))?;
    if atom.args.iter().any(|arg| arg.is_var()) {
        return Err(format!(
            "`{text}` is not ground; name constants, not variables"
        ));
    }
    Ok(rheo_reason::GroundAtom {
        pred: atom.pred,
        args: atom.args.iter().map(|arg| arg.name().to_string()).collect(),
        negated: atom.negated,
    })
}

fn witness_quality_tier(title_tokens: &[String], sentence: &str) -> u8 {
    let lower = sentence.to_lowercase();
    let trimmed = lower.trim_start();
    let folded: String = lower
        .chars()
        .filter(|ch| {
            !matches!(
                ch,
                '\'' | '"' | '\u{2018}' | '\u{2019}' | '\u{201c}' | '\u{201d}'
            )
        })
        .collect();
    let is_dialogue = trimmed.starts_with('"')
        || trimmed.starts_with('\u{201c}')
        || lower.contains(".\" he ")
        || lower.contains(".\" she ")
        || lower.contains(".\" they ");
    let has_explanatory_cue = [
        " is a ",
        " is an ",
        " is the ",
        " are ",
        " defined as ",
        " refers to ",
        " means ",
        " consists of ",
        " which ",
        "excrete",
        "filter",
        "regulat",
        "produc",
        "secret",
        "convert",
        "pump",
        "store",
        "transport",
        "absorb",
        "protect",
        "generat",
        "transmit",
        "detect",
        "maintain",
        "control",
        "balanc",
        "break down",
        "works by",
        "used for",
        "used to",
        "responsible for",
    ]
    .iter()
    .any(|cue| lower.contains(cue));
    let headword_shaped = title_tokens.iter().any(|token| {
        let folded_tok: String = token
            .chars()
            .filter(|ch| {
                !matches!(
                    ch,
                    '\'' | '"' | '\u{2018}' | '\u{2019}' | '\u{201c}' | '\u{201d}'
                )
            })
            .collect();
        !folded_tok.is_empty()
            && folded.starts_with(&folded_tok)
            && sentence.contains('[')
            && sentence.contains(']')
    });
    if is_dialogue {
        0
    } else if headword_shaped && has_explanatory_cue {
        3
    } else if has_explanatory_cue {
        2
    } else {
        1
    }
}

fn kind_rank(kind: &str) -> u8 {
    match kind {
        "definition" => 0,
        "passage" => 1,
        "mention" => 2,
        "measurement" => 3,
        "witness" => 4,
        _ => 5,
    }
}

fn reply_witnesses(document: &str, verdict: &Verdict) -> Vec<ScopeWitness> {
    let witness =
        |page: usize, sentence: &str, proof: Option<String>, kind: &'static str| ScopeWitness {
            document: document.to_string(),
            page,
            range_end: page,
            sentence: sentence.to_string(),
            proof,
            tier: Tier::Observed,
            kind,
        };
    match verdict {
        Verdict::Witness(w) => vec![witness(
            w.page,
            &w.sentence,
            Some(w.proof.clone()),
            "witness",
        )],
        Verdict::Witnesses(ws) => ws
            .iter()
            .map(|w| witness(w.page, &w.sentence, Some(w.proof.clone()), "witness"))
            .collect(),
        Verdict::Definition {
            claims, evidence, ..
        } => {
            let mut out: Vec<ScopeWitness> = claims
                .iter()
                .map(|claim| witness(claim.page, &claim.sentence, None, "definition"))
                .collect();
            out.extend(
                evidence
                    .iter()
                    .map(|r| witness(r.page, &r.sentence, r.proof.clone(), "passage")),
            );
            out
        }
        Verdict::Passages { rows, .. } => rows
            .iter()
            .map(|r| witness(r.page, &r.sentence, r.proof.clone(), "passage"))
            .collect(),
        Verdict::First { rows, .. }
        | Verdict::Count { rows, .. }
        | Verdict::Threshold { rows, .. } => rows
            .iter()
            .map(|r| witness(r.page, &r.sentence, r.proof.clone(), "passage"))
            .collect(),
        Verdict::Entities { rows, .. } => rows
            .iter()
            .map(|r| witness(r.page, &r.sentence, Some(r.proof.clone()), "mention"))
            .collect(),
        Verdict::Measurement { page, sentence, .. } => {
            vec![witness(*page, sentence, None, "measurement")]
        }
        Verdict::Known(view) => view
            .mentions
            .iter()
            .map(|(page, sentence)| witness(*page, sentence, None, "mention"))
            .collect(),
        _ => Vec::new(),
    }
}

/// A missing entity is a negative *for this document*, not a malformed
/// question. The single-document reader appends its cross-document guard to
/// the same message; in a scope fold the absence is exactly the per-member
/// negative.
fn is_local_absence(reason: &str) -> bool {
    reason.contains("is not an entity in this document")
        || (reason.contains("no entity named") && reason.contains("in this document"))
}

fn coverage_witness(document: &str, pages: usize) -> ScopeWitness {
    ScopeWitness {
        document: document.to_string(),
        page: 1,
        range_end: pages,
        sentence: format!("no witness in p1–p{pages}"),
        proof: None,
        tier: Tier::Coverage,
        kind: "coverage",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_terms_fold_plurals_and_version_digits() {
        let terms = title_terms("HTML5 Cookbook poems_Book");
        assert!(terms.contains("html"), "{terms:?}");
        assert!(terms.contains("html5"), "{terms:?}");
        assert!(terms.contains("poem"), "{terms:?}");
        assert!(terms.contains("poems"), "{terms:?}");
    }

    #[test]
    fn witness_kinds_rank_definition_before_evidence() {
        assert!(kind_rank("definition") < kind_rank("passage"));
        assert!(kind_rank("passage") < kind_rank("mention"));
        assert!(kind_rank("mention") < kind_rank("witness"));
        assert!(kind_rank("witness") < kind_rank("coverage"));
    }

    #[test]
    fn witness_quality_ranks_headword_and_mechanism_above_fiction_mention() {
        let tokens = vec!["kidney".to_string()];
        let headword = "kid'ney [A. S. cwith, neere, kidney.] One of the two organs (L. ren) which excrete the urine.";
        let explanatory = "The kidney filters blood and regulates fluid balance.";
        let plain = "The etymology mentions kidney alongside wallet.";
        let dialogue = "Right here.\" He touched a place over his left kidney.";
        assert_eq!(witness_quality_tier(&tokens, headword), 3);
        assert_eq!(witness_quality_tier(&tokens, explanatory), 2);
        assert_eq!(witness_quality_tier(&tokens, plain), 1);
        assert_eq!(witness_quality_tier(&tokens, dialogue), 0);
    }

    fn scope_witness(document: &str) -> ScopeWitness {
        ScopeWitness {
            document: document.to_string(),
            page: 1,
            range_end: 1,
            sentence: "Alice is here.".to_string(),
            proof: None,
            tier: Tier::Observed,
            kind: "witness",
        }
    }

    fn scoped_reply(verdict: ScopeVerdict) -> ScopeReply {
        ScopeReply {
            question: "who opened the door".to_string(),
            quantifier: Quantifier::Any,
            scope: "a, b".to_string(),
            members: vec![
                ScopeMember {
                    id: "a".to_string(),
                    status: MemberStatus::Witness,
                    pages: 2,
                    witnesses: vec![scope_witness("a")],
                    reason: None,
                },
                ScopeMember {
                    id: "b".to_string(),
                    status: MemberStatus::Unindexed,
                    pages: 0,
                    witnesses: Vec::new(),
                    reason: Some("unindexed".to_string()),
                },
            ],
            verdict,
            answer_kind: Some("witness"),
            answer_term: None,
            assumption: None,
        }
    }

    #[test]
    fn a_scope_reply_projects_and_certifies_itself() {
        let reply = scoped_reply(ScopeVerdict::Exists {
            witnesses: vec![scope_witness("a")],
        });
        assert_eq!(reply.coverage(), (1, 2));
        assert_eq!(reply.status(), "answer");
        assert_eq!(reply.outcome(), Outcome::Answered);
        assert_eq!(reply.reason_code(), "answered");
        assert_eq!(reply.witnesses().len(), 1);
        let json = reply.json();
        assert_eq!(json["status"], "answer");
        assert_eq!(json["coverage"]["total"], 2);
        let certificate = reply.certificate("all");
        verify_certificate(&certificate, None).expect("certificate verifies");
        assert!(verify_certificate(&serde_json::json!({}), None).is_err());
    }

    #[test]
    fn an_unknown_scope_reply_abstains() {
        let reply = scoped_reply(ScopeVerdict::Unknown {
            reason: "no member indexed".to_string(),
        });
        assert_eq!(reply.status(), "unknown");
        assert_eq!(reply.outcome(), Outcome::Unknown);
        assert_eq!(reply.reason_code(), "no_attested_answer");
        assert!(reply.witnesses().is_empty());
    }

    #[test]
    fn an_empty_exists_fold_is_unknown_for_a_wh_question_not_supported() {
        let empty = scoped_reply(ScopeVerdict::Exists {
            witnesses: Vec::new(),
        });
        assert_eq!(empty.status(), "unknown");
        assert_eq!(empty.outcome(), Outcome::Unknown);
        assert!(empty.to_string().starts_with("unknown:"), "{empty}");
        let mut yes_no = scoped_reply(ScopeVerdict::Exists {
            witnesses: Vec::new(),
        });
        yes_no.question = "is alice here".to_string();
        assert_eq!(yes_no.status(), "answer");
        assert_eq!(yes_no.outcome(), Outcome::Answered);
        assert!(yes_no.to_string().starts_with("no:"), "{yes_no}");
    }
}
