//! A bounded cross-projection ledger: prose and code facts enter one graph
//! with one provenance certificate. Connection authority is the shared
//! `cross_order` law over `Spec` and `CoreIR`; shared words alone are a named
//! `no_lawful_connector` refusal, not an answer.

use crate::adapter::fnv_str;
use crate::core_ir::CoreIR;
use crate::cross_order::CrossMember;
use crate::first_order::Outcome;
use crate::order::{Distinction, Highest};
use crate::spec::Spec;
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

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DerivationEdge {
    pub from: String,
    pub to: String,
    pub rule: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossGapKind {
    MissingProseSupport,
    MissingCodeSupport,
    NoLawfulConnector,
}

impl CrossGapKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::MissingProseSupport => "missing_prose_support",
            Self::MissingCodeSupport => "missing_code_support",
            Self::NoLawfulConnector => "no_lawful_connector",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossGap {
    pub kind: CrossGapKind,
    pub missing_projection: Option<Projection>,
    pub distinction: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossConnector {
    pub id: String,
    pub common_atoms: Vec<String>,
    pub differences: usize,
    pub rule: String,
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
    pub form_key: Option<String>,
    pub grid_atoms: BTreeSet<String>,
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
    pub connector: CrossConnector,
    pub edges: Vec<DerivationEdge>,
    pub digest: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CrossLedger {
    nodes: BTreeMap<String, SemanticClaimNode>,
    forms: BTreeMap<String, CrossMember>,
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

fn code_claim_id(source: &str, function: &str) -> String {
    format!("code:claim:{source}:{function}")
}

fn prose_spec_fields(spec: &Spec) -> (String, String, Option<String>, bool) {
    if let Some(claim) = crate::project_complex::signed_claim(spec) {
        return (
            claim.subject,
            claim.predicate,
            None,
            claim.polarity == "positive",
        );
    }
    if let Some(effect) = crate::spec::claim_effect(spec).or_else(|| spec.effects.first()) {
        let subject = if effect.subject.is_empty() {
            spec.claim.clone()
        } else {
            effect.subject.clone()
        };
        let predicate = if effect.relation.is_empty() {
            effect.kind.to_string()
        } else {
            format!("{} {}", effect.kind, effect.relation)
        };
        let object = (!effect.object.is_empty()).then(|| effect.object.clone());
        return (subject, predicate, object, true);
    }
    (spec.claim.clone(), "spec".to_string(), None, true)
}

impl CrossLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sources(&self) -> &BTreeMap<String, String> {
        &self.sources
    }

    pub fn claims(&self) -> Vec<&SemanticClaimNode> {
        self.nodes.values().collect()
    }

    fn is_current(&self, node: &SemanticClaimNode) -> bool {
        self.sources
            .get(&node.source)
            .is_none_or(|digest| *digest == node.source_digest)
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
    ) -> String {
        let id = match projection {
            Projection::Prose => format!(
                "prose:claim:{source}:{subject}:{predicate}:{}",
                object.unwrap_or("")
            ),
            Projection::Code => code_claim_id(source, subject),
        };
        let distinctions = distinctions(&format!(
            "{} {} {}",
            subject,
            predicate,
            object.unwrap_or("")
        ));
        let claim = self
            .nodes
            .entry(id.clone())
            .or_insert_with(|| SemanticClaimNode {
                id: id.clone(),
                projection,
                subject: subject.to_string(),
                predicate: predicate.to_string(),
                object: object.map(str::to_string),
                polarity,
                distinctions: BTreeSet::new(),
                form_key: None,
                grid_atoms: BTreeSet::new(),
                source: source.to_string(),
                span: span.to_string(),
                source_digest: source_digest.to_string(),
                rules: BTreeSet::new(),
            });
        claim.distinctions.extend(distinctions);
        claim.rules.insert(rule.to_string());
        claim.source_digest = source_digest.to_string();
        claim.span = span.to_string();
        id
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
        Ok(added)
    }

    /// Add one canonical prose projection. `spec` supplies the identity and
    /// grid; no connection follows from surface words alone.
    pub fn add_prose_spec(
        &mut self,
        source: &str,
        span: &str,
        source_digest: &str,
        spec: &Spec,
    ) -> Result<usize, String> {
        if spec.claim.trim().is_empty() && spec.effects.is_empty() {
            return Err("prose spec is empty".to_string());
        }
        self.sources
            .insert(source.to_string(), source_digest.to_string());
        let form_key = spec.key();
        let id = format!(
            "prose:form:{source}:{span}#{:016x}",
            fnv_str(&format!("{source}|{span}|{form_key}"))
        );
        let member = CrossMember::spec(id.clone(), spec.clone());
        let grid_atoms = member.grid().atoms();
        let (subject, predicate, object, polarity) = prose_spec_fields(spec);
        let mut node_distinctions = distinctions(&spec.claim);
        node_distinctions.extend(distinctions(&format!(
            "{} {} {}",
            subject,
            predicate,
            object.clone().unwrap_or_default()
        )));
        let mut rules = BTreeSet::new();
        rules.insert("prose:spec".to_string());
        let node = SemanticClaimNode {
            id: id.clone(),
            projection: Projection::Prose,
            subject,
            predicate,
            object,
            polarity,
            distinctions: node_distinctions,
            form_key: Some(form_key),
            grid_atoms,
            source: source.to_string(),
            span: span.to_string(),
            source_digest: source_digest.to_string(),
            rules,
        };
        self.nodes.insert(id.clone(), node);
        self.forms.insert(id, member);
        Ok(1)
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
        Ok(1)
    }

    /// Add one canonical code projection: the function's `CoreIR` joins the
    /// prose `Spec` through the shared order law.
    #[allow(clippy::too_many_arguments)]
    pub fn add_code_core(
        &mut self,
        source: &str,
        span: &str,
        source_digest: &str,
        function: &str,
        explanation: &str,
        core: &CoreIR,
    ) -> Result<usize, String> {
        if function.trim().is_empty() || explanation.trim().is_empty() {
            return Err("code projection needs a function and explanation".to_string());
        }
        self.sources
            .insert(source.to_string(), source_digest.to_string());
        let normalized_explanation = explanation.split_whitespace().collect::<Vec<_>>().join(" ");
        let form_key = core.key();
        let id = code_claim_id(source, function);
        let member = CrossMember::core(id.clone(), core.clone());
        let grid_atoms = member.grid().atoms();
        let mut node_distinctions = distinctions(function);
        node_distinctions.extend(distinctions(&normalized_explanation));
        let mut rules = BTreeSet::new();
        rules.insert("code:core".to_string());
        let node = SemanticClaimNode {
            id: id.clone(),
            projection: Projection::Code,
            subject: function.to_string(),
            predicate: normalized_explanation,
            object: None,
            polarity: true,
            distinctions: node_distinctions,
            form_key: Some(form_key),
            grid_atoms,
            source: source.to_string(),
            span: span.to_string(),
            source_digest: source_digest.to_string(),
            rules,
        };
        self.nodes.insert(id.clone(), node);
        self.forms.insert(id, member);
        Ok(1)
    }

    fn find_connector(&self, prose_id: &str, code_id: &str) -> Option<CrossConnector> {
        let prose_member = self.forms.get(prose_id)?;
        let code_member = self.forms.get(code_id)?;
        match crate::order::highest(&[prose_member.clone(), code_member.clone()]) {
            Highest::Found(found) => Some(CrossConnector {
                id: found.form.id.clone(),
                common_atoms: found.form.common.atoms().into_iter().collect(),
                differences: found.form.differences.len(),
                rule: "cross_order_highest".to_string(),
            }),
            Highest::Refused(_) | Highest::Frontier(_) => None,
        }
    }

    pub fn query_claim_distinction(
        &self,
        distinction: &str,
    ) -> Result<SemanticClaimCertificate, CrossGap> {
        let distinction = distinction.to_ascii_lowercase();
        let prose_nodes: Vec<&SemanticClaimNode> = self
            .nodes
            .values()
            .filter(|node| {
                node.projection == Projection::Prose
                    && node.distinctions.contains(&distinction)
                    && self.is_current(node)
            })
            .collect();
        if prose_nodes.is_empty() {
            return Err(CrossGap {
                kind: CrossGapKind::MissingProseSupport,
                missing_projection: Some(Projection::Prose),
                distinction: distinction.clone(),
                detail: format!("missing link: no prose claim or form attests `{distinction}`"),
            });
        }
        let code_nodes: Vec<&SemanticClaimNode> = self
            .nodes
            .values()
            .filter(|node| {
                node.projection == Projection::Code
                    && node.distinctions.contains(&distinction)
                    && self.is_current(node)
            })
            .collect();
        if code_nodes.is_empty() {
            return Err(CrossGap {
                kind: CrossGapKind::MissingCodeSupport,
                missing_projection: Some(Projection::Code),
                distinction: distinction.clone(),
                detail: format!("missing link: no code claim or form attests `{distinction}`"),
            });
        }
        let mut saw_form_pair = false;
        for prose in &prose_nodes {
            if !self.forms.contains_key(&prose.id) {
                continue;
            }
            for code in &code_nodes {
                if !self.forms.contains_key(&code.id) {
                    continue;
                }
                saw_form_pair = true;
                if let Some(connector) = self.find_connector(&prose.id, &code.id) {
                    let edges = vec![
                        DerivationEdge {
                            from: prose.id.clone(),
                            to: connector.id.clone(),
                            rule: "prose_spec_in_cross_order".to_string(),
                        },
                        DerivationEdge {
                            from: code.id.clone(),
                            to: connector.id.clone(),
                            rule: "code_core_in_cross_order".to_string(),
                        },
                    ];
                    let mut certificate = SemanticClaimCertificate {
                        distinction: distinction.clone(),
                        prose: (*prose).clone(),
                        code: (*code).clone(),
                        connector,
                        edges,
                        digest: String::new(),
                    };
                    certificate.digest = claim_certificate_digest(&certificate);
                    return Ok(certificate);
                }
            }
        }
        let detail = if saw_form_pair {
            format!(
                "no lawful cross-projection connector: prose and code both attest `{distinction}` but their canonical forms do not join"
            )
        } else {
            format!(
                "no lawful cross-projection connector: prose and code both attest `{distinction}` but one or both lack a canonical Spec/CoreIR form"
            )
        };
        Err(CrossGap {
            kind: CrossGapKind::NoLawfulConnector,
            missing_projection: None,
            distinction,
            detail,
        })
    }

    pub fn query_shared_distinction(&self) -> Result<SemanticClaimCertificate, CrossGap> {
        let prose: BTreeSet<String> = self
            .nodes
            .values()
            .filter(|node| node.projection == Projection::Prose && self.is_current(node))
            .flat_map(|node| node.distinctions.iter().cloned())
            .collect();
        let code: BTreeSet<String> = self
            .nodes
            .values()
            .filter(|node| node.projection == Projection::Code && self.is_current(node))
            .flat_map(|node| node.distinctions.iter().cloned())
            .collect();
        for word in prose.intersection(&code) {
            if let Ok(certificate) = self.query_claim_distinction(word) {
                return Ok(certificate);
            }
        }
        if prose.is_empty() {
            return Err(CrossGap {
                kind: CrossGapKind::MissingProseSupport,
                missing_projection: Some(Projection::Prose),
                distinction: String::new(),
                detail: "missing link: no current prose projection".to_string(),
            });
        }
        if code.is_empty() {
            return Err(CrossGap {
                kind: CrossGapKind::MissingCodeSupport,
                missing_projection: Some(Projection::Code),
                distinction: String::new(),
                detail: "missing link: no current code projection".to_string(),
            });
        }
        Err(CrossGap {
            kind: CrossGapKind::NoLawfulConnector,
            missing_projection: None,
            distinction: String::new(),
            detail:
                "no lawful cross-projection connector: no shared distinction joins a prose Spec to a code CoreIR"
                    .to_string(),
        })
    }

    pub fn replay_claim(&self, certificate: &SemanticClaimCertificate) -> bool {
        self.query_claim_distinction(&certificate.distinction)
            .is_ok_and(|fresh| fresh == *certificate)
    }
}

fn claim_certificate_digest(certificate: &SemanticClaimCertificate) -> String {
    let text = format!(
        "{}|{:?}|{:?}|{:?}|{:?}",
        certificate.distinction,
        certificate.prose,
        certificate.code,
        certificate.connector,
        certificate.edges
    );
    format!("{:016x}", fnv_str(&text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::first_order::evaluate_document;

    #[test]
    fn canonical_form_connects_prose_and_code_and_replays() {
        let prose = "returns 1 when x > 10; otherwise 0";
        let spec = crate::spec::project_prose("doc.md", prose).expect("prose spec");
        let core = crate::synth_body::body_from_spec(&spec)
            .expect("body")
            .lower();
        let mut ledger = CrossLedger::new();
        ledger
            .add_prose_spec("doc.md", "line 1", &source_digest(prose), &spec)
            .expect("prose form");
        ledger
            .add_code_core(
                "src/lib.rs",
                "line 1",
                &source_digest("fn classify(x: i64) -> i64 { if x > 10 { 1 } else { 0 } }"),
                "classify",
                "`classify` returns `1` when `x > 10`; otherwise `0`.",
                &core,
            )
            .expect("code form");
        let certificate = ledger
            .query_claim_distinction("otherwise")
            .expect("lawful connector");
        assert_eq!(certificate.prose.projection, Projection::Prose);
        assert_eq!(certificate.code.projection, Projection::Code);
        assert!(certificate.connector.id.starts_with("cross_"));
        assert!(!certificate.connector.common_atoms.is_empty());
        assert!(
            certificate
                .connector
                .common_atoms
                .iter()
                .any(|atom| atom.contains("branch"))
        );
        assert_eq!(certificate.connector.rule, "cross_order_highest");
        assert!(
            certificate
                .edges
                .iter()
                .any(|edge| { edge.rule == "prose_spec_in_cross_order" })
        );
        assert!(
            certificate
                .edges
                .iter()
                .any(|edge| edge.rule == "code_core_in_cross_order")
        );
        assert!(ledger.replay_claim(&certificate));
        let auto = ledger
            .query_shared_distinction()
            .expect("automatic lawful connector");
        assert_eq!(auto.connector.rule, "cross_order_highest");
        assert!(ledger.replay_claim(&auto));
        let mut changed = ledger.clone();
        changed
            .add_code_core(
                "src/lib.rs",
                "line 1",
                &source_digest("changed source"),
                "classify",
                "`classify` returns `1` when `x > 10`; otherwise `0`.",
                &core,
            )
            .expect("changed code form");
        assert!(!changed.replay_claim(&certificate));
    }

    #[test]
    fn lexical_overlap_without_a_canonical_form_refuses_by_name() {
        let prose = "Provenance is part of the answer.";
        let outcome = evaluate_document(prose, prose).expect("prose");
        let spec = crate::spec::project_prose("docs/testing.md", prose).expect("prose spec");
        let mut ledger = CrossLedger::new();
        ledger
            .add_prose_reading(
                "docs/testing.md",
                "line 15",
                &source_digest(prose),
                &outcome,
            )
            .expect("prose reading");
        ledger
            .add_prose_spec("docs/testing.md", "line 15", &source_digest(prose), &spec)
            .expect("prose form");
        ledger
            .add_code_explanation(
                "crates/rheo-reason/src/proofwriter.rs",
                "line 361",
                &source_digest("fn provenance_complete() {}"),
                "provenance_complete",
                "returns whether provenance is complete",
            )
            .expect("code explanation");
        ledger
            .add_code_core(
                "crates/rheo-reason/src/proofwriter.rs",
                "line 361",
                &source_digest("fn provenance_complete() {}"),
                "provenance_complete",
                "returns whether provenance is complete",
                &CoreIR::lit("complete"),
            )
            .expect("code form");
        let gap = ledger
            .query_claim_distinction("provenance")
            .expect_err("lexical overlap must refuse");
        assert_eq!(gap.kind, CrossGapKind::NoLawfulConnector);
        assert_eq!(gap.kind.code(), "no_lawful_connector");
        assert_eq!(gap.missing_projection, None);
        assert!(gap.detail.contains("prose and code both attest"));
        let missing_code = ledger
            .query_claim_distinction("answer")
            .expect_err("prose-only distinction");
        assert_eq!(missing_code.kind, CrossGapKind::MissingCodeSupport);
        assert_eq!(missing_code.missing_projection, Some(Projection::Code));
        let missing_prose = ledger
            .query_claim_distinction("complete")
            .expect_err("code-only distinction");
        assert_eq!(missing_prose.kind, CrossGapKind::MissingProseSupport);
        assert_eq!(missing_prose.missing_projection, Some(Projection::Prose));
    }
}
