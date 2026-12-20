//! A bounded cross-projection ledger: prose and code facts enter one claim
//! graph with one provenance certificate. A query that needs both projections
//! either returns the shared distinction receipt or names the missing
//! projection/distinction. No manual sync hook is needed: each projection
//! contributes attested words from its own reading/explanation provenance.

use crate::adapter::fnv_str;
use crate::first_order::Outcome;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Projection {
    Prose,
    Code,
}

impl Projection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Prose => "prose",
            Self::Code => "code",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimNode {
    pub id: String,
    pub projection: Projection,
    pub distinction: String,
    pub source: String,
    pub span: String,
    pub context: String,
    pub rules: BTreeSet<String>,
    pub source_digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DerivationEdge {
    pub from: String,
    pub to: String,
    pub rule: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossGap {
    pub missing_projection: Projection,
    pub distinction: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossCertificate {
    pub distinction: String,
    pub prose: ClaimNode,
    pub code: ClaimNode,
    pub edges: Vec<DerivationEdge>,
    pub digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticClaimNode {
    pub id: String,
    pub projection: Projection,
    pub subject: String,
    pub predicate: String,
    pub object: Option<String>,
    pub polarity: bool,
    pub distinctions: BTreeSet<String>,
    pub source: String,
    pub span: String,
    pub source_digest: String,
    pub rules: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticClaimCertificate {
    pub distinction: String,
    pub prose: SemanticClaimNode,
    pub code: SemanticClaimNode,
    pub edges: Vec<DerivationEdge>,
    pub digest: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CrossLedger {
    nodes: BTreeMap<String, ClaimNode>,
    claims: BTreeMap<String, SemanticClaimNode>,
    sources: BTreeMap<String, String>,
}

pub fn source_digest(text: &str) -> String {
    format!("{:016x}", fnv_str(text))
}

fn is_cross_stop_word(word: &str) -> bool {
    matches!(
        word,
        "the"
            | "and"
            | "for"
            | "with"
            | "from"
            | "that"
            | "this"
            | "these"
            | "those"
            | "are"
            | "was"
            | "were"
            | "has"
            | "have"
            | "had"
            | "into"
            | "onto"
            | "over"
            | "under"
            | "not"
            | "never"
            | "every"
            | "each"
            | "any"
            | "some"
            | "all"
            | "its"
            | "their"
            | "his"
            | "her"
            | "our"
            | "your"
            | "via"
            | "per"
            | "then"
            | "than"
            | "but"
            | "nor"
            | "also"
            | "only"
            | "same"
            | "one"
            | "two"
            | "takes"
            | "returns"
            | "nothing"
            | "mechanism"
            | "statement"
            | "arguments"
            | "argument"
            | "values"
            | "value"
            | "binds"
            | "loops"
            | "guards"
    )
}

fn distinctions(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut word = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            word.push(ch.to_ascii_lowercase());
        } else if !word.is_empty() {
            if word.len() >= 3 && !is_cross_stop_word(&word) {
                out.insert(std::mem::take(&mut word));
            } else {
                word.clear();
            }
        }
    }
    if word.len() >= 3 && !is_cross_stop_word(&word) {
        out.insert(word);
    }
    out
}

impl CrossLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sources(&self) -> &BTreeMap<String, String> {
        &self.sources
    }

    pub fn nodes(&self) -> Vec<&ClaimNode> {
        self.nodes.values().collect()
    }

    pub fn claims(&self) -> Vec<&SemanticClaimNode> {
        self.claims.values().collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn insert_claim(
        &mut self,
        projection: Projection,
        subject: &str,
        predicate: &str,
        object: Option<&str>,
        polarity: bool,
        source: &str,
        span: &str,
        source_digest: &str,
        rule: &str,
    ) {
        let id = match projection {
            Projection::Prose => {
                format!("prose:claim:{subject}:{predicate}:{}", object.unwrap_or(""))
            }
            Projection::Code => format!("code:claim:{subject}"),
        };
        let distinctions = distinctions(&format!(
            "{} {} {}",
            subject,
            predicate,
            object.unwrap_or("")
        ));
        let claim = self
            .claims
            .entry(id.clone())
            .or_insert_with(|| SemanticClaimNode {
                id,
                projection,
                subject: subject.to_string(),
                predicate: predicate.to_string(),
                object: object.map(str::to_string),
                polarity,
                distinctions: BTreeSet::new(),
                source: source.to_string(),
                span: span.to_string(),
                source_digest: source_digest.to_string(),
                rules: BTreeSet::new(),
            });
        claim.distinctions.extend(distinctions);
        claim.rules.insert(rule.to_string());
        claim.source_digest = source_digest.to_string();
    }

    #[allow(clippy::too_many_arguments)]
    fn insert_word(
        &mut self,
        projection: Projection,
        word: &str,
        source: &str,
        span: &str,
        context: &str,
        rule: &str,
        source_digest: &str,
    ) {
        let id = format!("{}:{}", projection.label(), word);
        let node = self.nodes.entry(id.clone()).or_insert_with(|| ClaimNode {
            id,
            projection,
            distinction: word.to_string(),
            source: source.to_string(),
            span: span.to_string(),
            context: context.to_string(),
            rules: BTreeSet::new(),
            source_digest: source_digest.to_string(),
        });
        node.rules.insert(rule.to_string());
        if !source_digest.is_empty() {
            node.source_digest = source_digest.to_string();
        }
    }

    pub fn add_prose_reading(
        &mut self,
        source: &str,
        span: &str,
        source_digest: &str,
        outcome: &Outcome,
    ) -> Result<usize, String> {
        if outcome.reading_provenance.is_empty() {
            return Err("prose reading has no provenance".to_string());
        }
        self.sources
            .insert(source.to_string(), source_digest.to_string());
        let mut added = 0usize;
        for frame in &outcome.frames {
            let context = frame.words.join(" ");
            let frame_rule = frame
                .rules
                .iter()
                .next()
                .cloned()
                .unwrap_or_else(|| "prose:frame".to_string());
            for word in distinctions(&frame.words.join(" ")) {
                self.insert_word(
                    Projection::Prose,
                    &word,
                    source,
                    span,
                    &context,
                    &frame_rule,
                    source_digest,
                );
                added += 1;
            }
        }
        for claim in &outcome.claims {
            let subject = claim.args.first().map(String::as_str).unwrap_or("");
            let object = claim.args.get(1).map(String::as_str);
            let predicate = claim.words.join(" ");
            self.insert_claim(
                Projection::Prose,
                subject,
                &predicate,
                object,
                claim.polarity,
                source,
                span,
                source_digest,
                "prose:claim",
            );
            added += 1;
        }
        for term in &outcome.named_terms {
            let words = distinctions(&term.replace('_', " "));
            for word in words {
                self.insert_word(
                    Projection::Prose,
                    &word,
                    source,
                    span,
                    term,
                    "prose:term",
                    source_digest,
                );
                added += 1;
            }
        }
        Ok(added)
    }

    pub fn add_code_explanation(
        &mut self,
        source: &str,
        span: &str,
        source_digest: &str,
        function: &str,
        explanation: &str,
    ) -> Result<usize, String> {
        if function.trim().is_empty() || explanation.trim().is_empty() {
            return Err("code projection needs a function and explanation".to_string());
        }
        self.sources
            .insert(source.to_string(), source_digest.to_string());
        let mut added = 0usize;
        for word in distinctions(function) {
            self.insert_word(
                Projection::Code,
                &word,
                source,
                span,
                function,
                "code:symbol",
                source_digest,
            );
            added += 1;
        }
        for word in distinctions(explanation) {
            self.insert_word(
                Projection::Code,
                &word,
                source,
                span,
                function,
                "code:explanation",
                source_digest,
            );
            added += 1;
        }
        let normalized_explanation = explanation.split_whitespace().collect::<Vec<_>>().join(" ");
        self.insert_claim(
            Projection::Code,
            function,
            &normalized_explanation,
            None,
            true,
            source,
            span,
            source_digest,
            "code:function_claim",
        );
        added += 1;
        Ok(added)
    }

    pub fn shared_distinctions(&self) -> Vec<String> {
        let prose: BTreeSet<&str> = self
            .nodes
            .values()
            .filter(|node| node.projection == Projection::Prose)
            .map(|node| node.distinction.as_str())
            .collect();
        let code: BTreeSet<&str> = self
            .nodes
            .values()
            .filter(|node| node.projection == Projection::Code)
            .map(|node| node.distinction.as_str())
            .collect();
        prose
            .intersection(&code)
            .map(|word| word.to_string())
            .collect()
    }

    pub fn query_distinction(&self, distinction: &str) -> Result<CrossCertificate, CrossGap> {
        let distinction = distinction.to_ascii_lowercase();
        let prose_id = format!("prose:{distinction}");
        let code_id = format!("code:{distinction}");
        let Some(prose) = self.nodes.get(&prose_id) else {
            return Err(CrossGap {
                missing_projection: Projection::Prose,
                distinction: distinction.clone(),
                detail: format!(
                    "missing link: the prose projection does not attest `{distinction}`"
                ),
            });
        };
        let Some(code) = self.nodes.get(&code_id) else {
            return Err(CrossGap {
                missing_projection: Projection::Code,
                distinction: distinction.clone(),
                detail: format!(
                    "missing link: the code projection does not attest `{distinction}`"
                ),
            });
        };
        let shared_id = format!("shared:{distinction}");
        let edges = vec![
            DerivationEdge {
                from: prose.id.clone(),
                to: shared_id.clone(),
                rule: "prose_attests_distinction".to_string(),
            },
            DerivationEdge {
                from: code.id.clone(),
                to: shared_id,
                rule: "code_attests_distinction".to_string(),
            },
        ];
        let mut certificate = CrossCertificate {
            distinction,
            prose: prose.clone(),
            code: code.clone(),
            edges,
            digest: String::new(),
        };
        certificate.digest = certificate_digest(&certificate);
        Ok(certificate)
    }

    pub fn query_shared_distinction(&self) -> Result<CrossCertificate, CrossGap> {
        for word in self.shared_distinctions() {
            if let Ok(certificate) = self.query_distinction(&word) {
                return Ok(certificate);
            }
        }
        Err(CrossGap {
            missing_projection: Projection::Code,
            distinction: String::new(),
            detail: "missing link: no distinction is attested by both projections".to_string(),
        })
    }

    pub fn query_claim_distinction(
        &self,
        distinction: &str,
    ) -> Result<SemanticClaimCertificate, CrossGap> {
        let distinction = distinction.to_ascii_lowercase();
        let Some(prose) = self.claims.values().find(|claim| {
            claim.projection == Projection::Prose && claim.distinctions.contains(&distinction)
        }) else {
            return Err(CrossGap {
                missing_projection: Projection::Prose,
                distinction: distinction.clone(),
                detail: format!("missing link: no prose claim attests `{distinction}`"),
            });
        };
        let Some(code) = self.claims.values().find(|claim| {
            claim.projection == Projection::Code && claim.distinctions.contains(&distinction)
        }) else {
            return Err(CrossGap {
                missing_projection: Projection::Code,
                distinction: distinction.clone(),
                detail: format!("missing link: no code claim attests `{distinction}`"),
            });
        };
        let shared_id = format!("shared:claim:{distinction}");
        let mut certificate = SemanticClaimCertificate {
            distinction,
            prose: prose.clone(),
            code: code.clone(),
            edges: vec![
                DerivationEdge {
                    from: prose.id.clone(),
                    to: shared_id.clone(),
                    rule: "prose_claim_attests_distinction".to_string(),
                },
                DerivationEdge {
                    from: code.id.clone(),
                    to: shared_id,
                    rule: "code_claim_attests_distinction".to_string(),
                },
            ],
            digest: String::new(),
        };
        certificate.digest = claim_certificate_digest(&certificate);
        Ok(certificate)
    }

    pub fn replay_claim(&self, certificate: &SemanticClaimCertificate) -> bool {
        self.query_claim_distinction(&certificate.distinction)
            .is_ok_and(|fresh| fresh == *certificate)
    }

    pub fn replay(&self, certificate: &CrossCertificate) -> bool {
        self.query_distinction(&certificate.distinction)
            .is_ok_and(|fresh| fresh == *certificate)
    }
}

fn certificate_digest(certificate: &CrossCertificate) -> String {
    let text = format!(
        "{}|{:?}|{:?}|{:?}",
        certificate.distinction, certificate.prose, certificate.code, certificate.edges
    );
    format!("{:016x}", fnv_str(&text))
}

fn claim_certificate_digest(certificate: &SemanticClaimCertificate) -> String {
    let text = format!(
        "{}|{:?}|{:?}|{:?}",
        certificate.distinction, certificate.prose, certificate.code, certificate.edges
    );
    format!("{:016x}", fnv_str(&text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::first_order::evaluate_document;

    #[test]
    fn cross_ledger_answers_shared_distinction_and_names_gaps() {
        let prose = "Provenance is part of the answer.";
        let outcome = evaluate_document(prose, prose).expect("prose");
        let mut ledger = CrossLedger::new();
        ledger
            .add_prose_reading(
                "docs/testing.md",
                "line 15",
                &source_digest(prose),
                &outcome,
            )
            .expect("prose projection");
        ledger
            .add_code_explanation(
                "crates/rheo-reason/src/proofwriter.rs",
                "line 171",
                &source_digest("fn provenance_complete() {}"),
                "provenance_complete",
                "returns whether provenance is complete",
            )
            .expect("code projection");
        let claim_certificate = ledger
            .query_claim_distinction("provenance")
            .expect("shared semantic claim");
        assert_eq!(claim_certificate.prose.projection, Projection::Prose);
        assert_eq!(claim_certificate.code.projection, Projection::Code);
        assert!(claim_certificate.prose.subject.contains("provenance"));
        assert!(claim_certificate.code.subject.contains("provenance"));
        assert!(ledger.replay_claim(&claim_certificate));
        let certificate = ledger
            .query_distinction("provenance")
            .expect("shared provenance");
        assert_eq!(certificate.prose.projection, Projection::Prose);
        assert_eq!(certificate.code.projection, Projection::Code);
        assert!(ledger.replay(&certificate));
        let gap = ledger
            .query_distinction("answer")
            .expect_err("missing code distinction");
        assert_eq!(gap.missing_projection, Projection::Code);
        assert!(gap.detail.contains("code projection"));
        let gap = ledger
            .query_distinction("complete")
            .expect_err("missing prose distinction");
        assert_eq!(gap.missing_projection, Projection::Prose);
        let mut stale = ledger.clone();
        stale
            .add_code_explanation(
                "crates/rheo-reason/src/proofwriter.rs",
                "line 172",
                &source_digest("changed source"),
                "provenance_complete",
                "returns whether provenance is complete and updated",
            )
            .expect("changed provenance projection");
        assert!(!stale.replay(&certificate));
    }
}
