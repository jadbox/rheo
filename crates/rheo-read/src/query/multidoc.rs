//! Multi-document scope: fold per-document typed answers with one quantifier.
//!
//! This is a host-level fold, not a new logic. Each document is answered by the
//! ordinary reader; the fold turns those answers into `Exists` or `Forall`.
//! A negative is a fact about the searched scope, never about the world:
//! an empty scope, an unindexed member, or a malformed question is `Unknown`.

use super::reply::Verdict;
use super::reply_with_text;
use crate::graph::GraphReport;
use crate::index::IndexReport;
use crate::wordnet::WordNet;
use std::fmt;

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
}

impl Tier {
    pub fn label(self) -> &'static str {
        match self {
            Tier::Observed => "Observed",
            Tier::Coverage => "Coverage",
        }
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
            ScopeVerdict::Exists { .. } | ScopeVerdict::Forall { .. } => "answer",
            ScopeVerdict::Unknown { .. } => "unknown",
        }
    }

    pub fn witnesses(&self) -> &[ScopeWitness] {
        match &self.verdict {
            ScopeVerdict::Exists { witnesses } => witnesses,
            ScopeVerdict::Forall { counterexamples } => counterexamples,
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
            ScopeVerdict::Unknown { reason } => serde_json::json!({
                "kind": "unknown",
                "reason": reason,
            }),
        };
        serde_json::json!({
            "status": self.status(),
            "question": self.question,
            "quantifier": self.quantifier.label(),
            "scope": self.scope,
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

impl fmt::Display for ScopeReply {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (indexed, total) = self.coverage();
        match &self.verdict {
            ScopeVerdict::Exists { witnesses } if witnesses.is_empty() => {
                write!(
                    formatter,
                    "no: no witness in any of {total} documents (coverage {indexed}/{total})"
                )
            }
            ScopeVerdict::Exists { witnesses } => {
                writeln!(
                    formatter,
                    "yes: {} witness(es) (coverage {indexed}/{total})",
                    witnesses.len()
                )?;
                for witness in witnesses {
                    writeln!(
                        formatter,
                        "  - {} p{} — {} [{}]",
                        witness.document,
                        witness.page,
                        witness.sentence,
                        witness.tier.label()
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
                for witness in counterexamples {
                    writeln!(
                        formatter,
                        "  - {} p{}–p{} — {} [{}]",
                        witness.document,
                        witness.page,
                        witness.range_end,
                        witness.sentence,
                        witness.tier.label()
                    )?;
                }
                Ok(())
            }
            ScopeVerdict::Unknown { reason } => {
                write!(formatter, "unknown: {reason} (coverage {indexed}/{total})")
            }
        }
    }
}

/// Fold one question over the scope. The caller resolves the members; this
/// never ranks, samples, or reads an ambient document.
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
        match reply_with_text(
            question,
            document.index,
            document.graph,
            wordnet,
            None,
            Some(document.text),
        ) {
            Ok(reply) => match &reply.verdict {
                Verdict::Unknown(reason) => {
                    members.push(ScopeMember {
                        id: document.id.clone(),
                        status: MemberStatus::NoWitness,
                        pages: document.index.pages,
                        witnesses: Vec::new(),
                        reason: Some(reason.clone()),
                    });
                }
                Verdict::Refused(reason) if is_local_absence(reason) => {
                    members.push(ScopeMember {
                        id: document.id.clone(),
                        status: MemberStatus::NoWitness,
                        pages: document.index.pages,
                        witnesses: Vec::new(),
                        reason: Some(reason.clone()),
                    });
                }
                Verdict::Refused(reason) => {
                    members.push(ScopeMember {
                        id: document.id.clone(),
                        status: MemberStatus::Malformed,
                        pages: document.index.pages,
                        witnesses: Vec::new(),
                        reason: Some(reason.clone()),
                    });
                    unknown.get_or_insert_with(|| {
                        format!("`{}` refuses the question: {reason}", document.id)
                    });
                }
                verdict => {
                    let witnesses = reply_witnesses(&document.id, verdict);
                    if witnesses.is_empty() {
                        members.push(ScopeMember {
                            id: document.id.clone(),
                            status: MemberStatus::Malformed,
                            pages: document.index.pages,
                            witnesses: Vec::new(),
                            reason: Some("the answer is not a per-document witness".to_string()),
                        });
                        unknown.get_or_insert_with(|| {
                            format!("`{}` has no per-document witness", document.id)
                        });
                    } else {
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
            },
            Err(reason) if is_local_absence(&reason) => {
                members.push(ScopeMember {
                    id: document.id.clone(),
                    status: MemberStatus::NoWitness,
                    pages: document.index.pages,
                    witnesses: Vec::new(),
                    reason: Some(reason),
                });
            }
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
        question: question.to_string(),
        quantifier,
        scope: scope.to_string(),
        members,
        verdict,
    }
}

fn reply_witnesses(document: &str, verdict: &Verdict) -> Vec<ScopeWitness> {
    let witness = |page: usize, sentence: &str, proof: Option<String>| ScopeWitness {
        document: document.to_string(),
        page,
        range_end: page,
        sentence: sentence.to_string(),
        proof,
        tier: Tier::Observed,
    };
    match verdict {
        Verdict::Witness(w) => vec![witness(w.page, &w.sentence, Some(w.proof.clone()))],
        Verdict::Witnesses(ws) => ws
            .iter()
            .map(|w| witness(w.page, &w.sentence, Some(w.proof.clone())))
            .collect(),
        Verdict::Definition {
            claims, evidence, ..
        } => {
            let mut out: Vec<ScopeWitness> = claims
                .iter()
                .map(|claim| witness(claim.page, &claim.sentence, None))
                .collect();
            out.extend(
                evidence
                    .iter()
                    .map(|r| witness(r.page, &r.sentence, r.proof.clone())),
            );
            out
        }
        Verdict::Passages { rows, .. }
        | Verdict::First { rows, .. }
        | Verdict::Count { rows, .. }
        | Verdict::Threshold { rows, .. } => rows
            .iter()
            .map(|r| witness(r.page, &r.sentence, r.proof.clone()))
            .collect(),
        Verdict::Entities { rows, .. } => rows
            .iter()
            .map(|r| witness(r.page, &r.sentence, Some(r.proof.clone())))
            .collect(),
        Verdict::Measurement { page, sentence, .. } => vec![witness(*page, sentence, None)],
        Verdict::Known(view) => view
            .mentions
            .iter()
            .map(|(page, sentence)| witness(*page, sentence, None))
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
    }
}
