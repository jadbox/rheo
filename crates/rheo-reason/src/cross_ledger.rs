//! A bounded cross-projection ledger: prose and code facts enter one graph
//! with one provenance certificate. Connection authority is the shared
//! `cross_order` law over `Spec` and `CoreIR`; shared words alone are a named
//! `no_lawful_connector` refusal, not an answer. An ambiguous frontier is
//! refused by name, never resolved by insertion order.

use crate::adapter::fnv_str;
use crate::core_ir::CoreIR;
use crate::cross_order::{CrossForm, CrossMember};
use crate::first_order::Outcome;
use crate::order::{Distinction, Highest, Refusal};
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
    AmbiguousConnector,
    OrderRefused,
}

impl CrossGapKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::MissingProseSupport => "missing_prose_support",
            Self::MissingCodeSupport => "missing_code_support",
            Self::NoLawfulConnector => "no_lawful_connector",
            Self::AmbiguousConnector => "ambiguous_connector",
            Self::OrderRefused => "order_refused",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossGap {
    pub kind: CrossGapKind,
    pub missing_projection: Option<Projection>,
    pub distinction: String,
    pub order_refusal: Option<String>,
    pub candidates: Vec<String>,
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

enum PairJoin {
    Found(CrossConnector),
    Frontier(Vec<CrossConnector>),
    Refused { code: String },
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
        let polarity = !matches!(effect.kind, "negated_predicate" | "negated_relation");
        return (subject, predicate, object, polarity);
    }
    (spec.claim.clone(), "spec".to_string(), None, true)
}

fn connector_from_form(form: CrossForm, rule: &str) -> CrossConnector {
    CrossConnector {
        id: form.id,
        common_atoms: form.common.atoms().into_iter().collect(),
        differences: form.differences.len(),
        rule: rule.to_string(),
    }
}

fn refusal_code(refusal: &Refusal<CrossMember>) -> String {
    match refusal {
        Refusal::TooFew { .. } => "too_few".to_string(),
        Refusal::TooMany { .. } => "too_many".to_string(),
        Refusal::NoCommonForm { .. } => "no_common_form".to_string(),
        Refusal::NotConnected { .. } => "not_connected".to_string(),
        Refusal::Conflict { reason, .. } => format!("conflict: {reason}"),
        Refusal::FuelExhausted { .. } => "fuel_exhausted".to_string(),
        Refusal::MalformedGrid { reason, .. } => format!("malformed_grid: {reason}"),
        Refusal::Lossy { .. } => "lossy".to_string(),
    }
}

fn candidate_label(
    prose: &SemanticClaimNode,
    code: &SemanticClaimNode,
    connector: &CrossConnector,
) -> String {
    format!("{}({}<->{})", connector.id, prose.id, code.id)
}

fn gap(
    kind: CrossGapKind,
    missing_projection: Option<Projection>,
    distinction: impl Into<String>,
    order_refusal: Option<String>,
    candidates: Vec<String>,
    detail: impl Into<String>,
) -> CrossGap {
    CrossGap {
        kind,
        missing_projection,
        distinction: distinction.into(),
        order_refusal,
        candidates,
        detail: detail.into(),
    }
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

    fn attach_prose_form(&mut self, id: &str, spec: &Spec) {
        let member = CrossMember::spec(id.to_string(), spec.clone());
        let grid_atoms = member.grid().atoms();
        if let Some(node) = self.nodes.get_mut(id) {
            node.form_key = Some(spec.key());
            node.grid_atoms = grid_atoms;
            node.rules.insert("prose:spec".to_string());
        }
        self.forms.insert(id.to_string(), member);
    }

    fn insert_prose_form(
        &mut self,
        source: &str,
        span: &str,
        source_digest: &str,
        spec: &Spec,
        rule: &str,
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
        rules.insert(rule.to_string());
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
        let specs = outcome.claim_specs(source);
        let mut added = 0usize;
        let mut attached_keys = BTreeSet::new();
        for (claim, spec) in outcome.claims.iter().zip(specs.iter()) {
            let subject = claim.args.first().map(String::as_str).unwrap_or("");
            let object = claim.args.get(1).map(String::as_str);
            let predicate = claim.words.join(" ");
            let id = self.insert_claim(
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
            self.attach_prose_form(&id, spec);
            attached_keys.insert(spec.key());
            added += 1;
        }
        for spec in outcome.argument_specs(source) {
            if attached_keys.contains(&spec.key()) {
                continue;
            }
            added +=
                self.insert_prose_form(source, span, source_digest, &spec, "prose:argument")?;
        }
        Ok(added)
    }

    /// Add one canonical prose projection from an explicit `Spec`. Outcome
    /// claims attach the same canonical form automatically in
    /// `add_prose_reading`.
    pub fn add_prose_spec(
        &mut self,
        source: &str,
        span: &str,
        source_digest: &str,
        spec: &Spec,
    ) -> Result<usize, String> {
        self.insert_prose_form(source, span, source_digest, spec, "prose:spec")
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

    /// Add one canonical code-contract projection. Its `Spec` grid is the same
    /// language as prose, but the member key stays projection-distinct.
    #[allow(clippy::too_many_arguments)]
    pub fn add_code_spec(
        &mut self,
        source: &str,
        span: &str,
        source_digest: &str,
        function: &str,
        explanation: &str,
        spec: &Spec,
    ) -> Result<usize, String> {
        if function.trim().is_empty() || explanation.trim().is_empty() {
            return Err("code projection needs a function and explanation".to_string());
        }
        if spec.claim.trim().is_empty() && spec.effects.is_empty() {
            return Err("code spec is empty".to_string());
        }
        self.sources
            .insert(source.to_string(), source_digest.to_string());
        let normalized_explanation = explanation.split_whitespace().collect::<Vec<_>>().join(" ");
        let form_key = spec.key();
        let id = code_claim_id(source, function);
        let member = CrossMember::contract(id.clone(), spec.clone());
        let grid_atoms = member.grid().atoms();
        let mut node_distinctions = distinctions(function);
        node_distinctions.extend(distinctions(&normalized_explanation));
        node_distinctions.extend(distinctions(&spec.claim));
        let mut rules = BTreeSet::new();
        rules.insert("code:spec".to_string());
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

    fn join_pair(&self, prose_id: &str, code_id: &str) -> Option<PairJoin> {
        let prose_member = self.forms.get(prose_id)?;
        let code_member = self.forms.get(code_id)?;
        Some(
            match crate::order::highest(&[prose_member.clone(), code_member.clone()]) {
                Highest::Found(found) => {
                    PairJoin::Found(connector_from_form(found.form, "cross_order_highest"))
                }
                Highest::Frontier(forms) => PairJoin::Frontier(
                    forms
                        .into_iter()
                        .map(|found| connector_from_form(found.form, "cross_order_frontier"))
                        .collect(),
                ),
                Highest::Refused(refusal) => PairJoin::Refused {
                    code: refusal_code(&refusal),
                },
            },
        )
    }

    pub fn query_claim_distinction(
        &self,
        distinction: &str,
    ) -> Result<SemanticClaimCertificate, CrossGap> {
        self.query_claim_distinction_masked(distinction, None)
    }

    /// Query the same ledger while masking one connector id. The counterfactual
    /// is used by the answer-envelope receipt: a connector that does not alter
    /// the envelope digest is advisory, never causal.
    pub fn query_claim_distinction_masked(
        &self,
        distinction: &str,
        masked_connector: Option<&str>,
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
            return Err(gap(
                CrossGapKind::MissingProseSupport,
                Some(Projection::Prose),
                &distinction,
                None,
                Vec::new(),
                format!("missing link: no prose claim or form attests `{distinction}`"),
            ));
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
            return Err(gap(
                CrossGapKind::MissingCodeSupport,
                Some(Projection::Code),
                &distinction,
                None,
                Vec::new(),
                format!("missing link: no code claim or form attests `{distinction}`"),
            ));
        }
        let mut candidates: Vec<(&SemanticClaimNode, &SemanticClaimNode, CrossConnector)> =
            Vec::new();
        let mut refusals = Vec::new();
        let mut saw_form_pair = false;
        let mut masked_skipped = false;
        for prose in &prose_nodes {
            if !self.forms.contains_key(&prose.id) {
                continue;
            }
            for code in &code_nodes {
                if !self.forms.contains_key(&code.id) {
                    continue;
                }
                saw_form_pair = true;
                match self.join_pair(&prose.id, &code.id) {
                    Some(PairJoin::Found(connector)) => {
                        if masked_connector == Some(connector.id.as_str()) {
                            masked_skipped = true;
                        } else {
                            candidates.push((*prose, *code, connector));
                        }
                    }
                    Some(PairJoin::Frontier(connectors)) => {
                        for connector in connectors {
                            if masked_connector == Some(connector.id.as_str()) {
                                masked_skipped = true;
                                continue;
                            }
                            candidates.push((*prose, *code, connector));
                        }
                    }
                    Some(PairJoin::Refused { code }) => {
                        refusals.push(code);
                    }
                    None => {}
                }
            }
        }
        if candidates.len() > 1 {
            let mut candidate_ids: Vec<String> = candidates
                .iter()
                .map(|(prose, code, connector)| candidate_label(prose, code, connector))
                .collect();
            candidate_ids.sort();
            candidate_ids.dedup();
            return Err(gap(
                CrossGapKind::AmbiguousConnector,
                None,
                &distinction,
                None,
                candidate_ids.clone(),
                format!(
                    "ambiguous cross-projection connector: frontier of {} lawful connectors supports `{distinction}`: {}",
                    candidate_ids.len(),
                    candidate_ids.join(", ")
                ),
            ));
        }
        if let Some((prose, code, connector)) = candidates.pop() {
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
                prose: prose.clone(),
                code: code.clone(),
                connector,
                edges,
                digest: String::new(),
            };
            certificate.digest = claim_certificate_digest(&certificate);
            return Ok(certificate);
        }
        if masked_skipped && refusals.is_empty() {
            return Err(gap(
                CrossGapKind::NoLawfulConnector,
                None,
                &distinction,
                None,
                Vec::new(),
                format!(
                    "no lawful cross-projection connector: connector `{}` is masked in this counterfactual",
                    masked_connector.unwrap_or_default()
                ),
            ));
        }
        if !refusals.is_empty() {
            refusals.sort();
            refusals.dedup();
            let refusal = refusals.remove(0);
            return Err(gap(
                CrossGapKind::OrderRefused,
                None,
                &distinction,
                Some(refusal.clone()),
                Vec::new(),
                format!(
                    "cross-projection order refused `{distinction}`: {refusal} for the canonical prose/code forms"
                ),
            ));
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
        Err(gap(
            CrossGapKind::NoLawfulConnector,
            None,
            distinction,
            None,
            Vec::new(),
            detail,
        ))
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
        let mut certificates: BTreeMap<(String, String, String), SemanticClaimCertificate> =
            BTreeMap::new();
        let mut first_error: Option<CrossGap> = None;
        for word in prose.intersection(&code) {
            match self.query_claim_distinction(word) {
                Ok(certificate) => {
                    let key = (
                        certificate.connector.id.clone(),
                        certificate.prose.id.clone(),
                        certificate.code.id.clone(),
                    );
                    certificates.entry(key).or_insert(certificate);
                }
                Err(error) if error.kind == CrossGapKind::AmbiguousConnector => {
                    return Err(error);
                }
                Err(error) => {
                    if first_error.is_none() {
                        first_error = Some(error);
                    }
                }
            }
        }
        if certificates.len() == 1 {
            return Ok(certificates.into_values().next().expect("one certificate"));
        }
        if certificates.len() > 1 {
            let candidates: Vec<String> = certificates
                .into_keys()
                .map(|(connector, prose, code)| format!("{connector}({prose}<->{code})"))
                .collect();
            return Err(gap(
                CrossGapKind::AmbiguousConnector,
                None,
                String::new(),
                None,
                candidates.clone(),
                format!(
                    "ambiguous cross-projection connector: frontier of {} lawful connectors supports the shared distinctions: {}",
                    candidates.len(),
                    candidates.join(", ")
                ),
            ));
        }
        if let Some(error) = first_error {
            return Err(error);
        }
        if prose.is_empty() {
            return Err(gap(
                CrossGapKind::MissingProseSupport,
                Some(Projection::Prose),
                String::new(),
                None,
                Vec::new(),
                "missing link: no current prose projection",
            ));
        }
        if code.is_empty() {
            return Err(gap(
                CrossGapKind::MissingCodeSupport,
                Some(Projection::Code),
                String::new(),
                None,
                Vec::new(),
                "missing link: no current code projection",
            ));
        }
        Err(gap(
            CrossGapKind::NoLawfulConnector,
            None,
            String::new(),
            None,
            Vec::new(),
            "no lawful cross-projection connector: no shared distinction joins a prose Spec to a code CoreIR",
        ))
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
                .any(|edge| edge.rule == "prose_spec_in_cross_order")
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
    fn masking_a_selected_connector_removes_only_that_counterfactual() {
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
                &source_digest("fn classify() {}"),
                "classify",
                "`classify` returns `1` when `x > 10`; otherwise `0`.",
                &core,
            )
            .expect("code form");
        let certificate = ledger
            .query_claim_distinction("otherwise")
            .expect("baseline connector");
        let masked = ledger
            .query_claim_distinction_masked("otherwise", Some(&certificate.connector.id))
            .expect_err("masked connector");
        assert_eq!(masked.kind, CrossGapKind::NoLawfulConnector);
        assert!(masked.detail.contains("masked in this counterfactual"));
        let untouched = ledger
            .query_claim_distinction_masked("otherwise", Some("cross_unused"))
            .expect("unrelated mask leaves the connector");
        assert_eq!(untouched, certificate);
    }

    #[test]
    fn lexical_overlap_names_missing_support_and_order_refusal() {
        let prose = "Provenance is part of the answer.";
        let outcome = evaluate_document(prose, prose).expect("prose");
        let spec = crate::spec::project_prose("docs/testing.md", prose).expect("prose spec");
        let code_source = source_digest("fn provenance_complete() {}");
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
                &code_source,
                "provenance_complete",
                "returns whether provenance is complete",
            )
            .expect("code explanation");
        let gap = ledger
            .query_claim_distinction("provenance")
            .expect_err("no code form, lexical overlap only");
        assert_eq!(gap.kind, CrossGapKind::NoLawfulConnector);
        assert_eq!(gap.kind.code(), "no_lawful_connector");
        assert_eq!(gap.missing_projection, None);
        assert!(gap.detail.contains("one or both lack"));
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
        ledger
            .add_code_core(
                "crates/rheo-reason/src/proofwriter.rs",
                "line 361",
                &code_source,
                "provenance_complete",
                "returns whether provenance is complete",
                &CoreIR::lit("complete"),
            )
            .expect("code form");
        let refused = ledger
            .query_claim_distinction("provenance")
            .expect_err("incompatible canonical forms");
        assert_eq!(refused.kind, CrossGapKind::OrderRefused);
        assert_eq!(refused.order_refusal.as_deref(), Some("no_common_form"));
        assert!(refused.detail.contains("cross-projection order refused"));
    }

    #[test]
    fn ambiguous_connectors_return_a_named_frontier() {
        let prose = "returns 1 when x > 10; otherwise 0";
        let spec = crate::spec::project_prose("doc.md", prose).expect("prose spec");
        let core_a = crate::synth_body::body_from_spec(&spec)
            .expect("body")
            .lower();
        let core_b = CoreIR::branch(CoreIR::lit("x > 10"), CoreIR::lit("1"), CoreIR::lit("2"));
        let mut ledger = CrossLedger::new();
        ledger
            .add_prose_spec("doc.md", "line 1", &source_digest(prose), &spec)
            .expect("prose form");
        ledger
            .add_code_core(
                "src/a.rs",
                "line 1",
                &source_digest("fn a() {}"),
                "classify_a",
                "`classify_a` returns `1` when `x > 10`; otherwise `0`.",
                &core_a,
            )
            .expect("code core a");
        ledger
            .add_code_core(
                "src/b.rs",
                "line 1",
                &source_digest("fn b() {}"),
                "classify_b",
                "`classify_b` returns `1` when `x > 10`; otherwise `2`.",
                &core_b,
            )
            .expect("code core b");
        let gap = ledger
            .query_claim_distinction("otherwise")
            .expect_err("two lawful connectors");
        assert_eq!(gap.kind, CrossGapKind::AmbiguousConnector);
        assert_eq!(gap.kind.code(), "ambiguous_connector");
        assert_eq!(gap.order_refusal, None);
        assert!(gap.candidates.len() >= 2, "{gap:?}");
        assert!(gap.detail.contains("frontier"), "{gap:?}");
    }

    #[test]
    fn whole_argument_outcome_forms_join_code_contracts() {
        let prose = "Every cat is an animal.";
        let outcome = evaluate_document(prose, prose).expect("prose");
        let argument_specs = outcome.argument_specs("docs/claim.md");
        let universal = argument_specs
            .iter()
            .find(|spec| {
                spec.effects
                    .first()
                    .is_some_and(|effect| effect.kind == "forall")
            })
            .expect("forall form");
        let mut code_spec = universal.clone();
        for effect in &mut code_spec.effects {
            effect.span.source = "src/lib.rs".to_string();
            effect.span.line = 1;
        }
        let mut ledger = CrossLedger::new();
        ledger
            .add_prose_reading("docs/claim.md", "line 1", &source_digest(prose), &outcome)
            .expect("prose reading");
        assert!(ledger.claims().iter().any(|node| {
            node.projection == Projection::Prose
                && node
                    .form_key
                    .as_deref()
                    .is_some_and(|key| key.starts_with("forall"))
        }));
        ledger
            .add_code_spec(
                "src/lib.rs",
                "line 1",
                &source_digest("fn cats_are_animals() -> bool { true }"),
                "cats_are_animals",
                "Every cat is an animal.",
                &code_spec,
            )
            .expect("code contract");
        let certificate = ledger
            .query_claim_distinction("animal")
            .expect("universal prose joins code contract");
        assert_eq!(certificate.prose.projection, Projection::Prose);
        assert_eq!(certificate.code.projection, Projection::Code);
        assert!(
            certificate
                .connector
                .common_atoms
                .iter()
                .any(|atom| atom.contains("forall"))
        );
        assert!(
            certificate
                .edges
                .iter()
                .any(|edge| edge.rule == "prose_spec_in_cross_order")
        );
        assert!(ledger.replay_claim(&certificate));

        let ambiguous_text = "Either the cat is small or the cat is large.\nThe cat is small.";
        let ambiguous = evaluate_document(ambiguous_text, "The cat is small.").expect("ambiguous");
        let mut forms = CrossLedger::new();
        forms
            .add_prose_reading(
                "docs/claim.md",
                "line 1",
                &source_digest(ambiguous_text),
                &ambiguous,
            )
            .expect("ambiguous reading");
        let disjunctions: Vec<&SemanticClaimNode> = forms
            .claims()
            .into_iter()
            .filter(|node| {
                node.projection == Projection::Prose
                    && node
                        .form_key
                        .as_deref()
                        .is_some_and(|key| key.contains("disjunction"))
            })
            .collect();
        assert!(
            disjunctions.len() >= 2,
            "ambiguous readings must remain distinct forms: {disjunctions:?}"
        );
    }

    #[test]
    fn natural_outcome_claims_attach_canonical_spec_and_join_code_contract() {
        let prose = "Anne is smart.";
        let outcome = evaluate_document(prose, prose).expect("prose");
        let code_spec = crate::spec::project_prose("src/lib.rs", prose).expect("code contract");
        let mut ledger = CrossLedger::new();
        ledger
            .add_prose_reading("docs/claim.md", "line 1", &source_digest(prose), &outcome)
            .expect("prose reading");
        assert!(ledger.claims().iter().any(|node| {
            node.projection == Projection::Prose
                && node.form_key.is_some()
                && !node.grid_atoms.is_empty()
        }));
        ledger
            .add_code_spec(
                "src/lib.rs",
                "line 1",
                &source_digest("fn anne_smart() -> bool { true }"),
                "anne_smart",
                "Anne is smart.",
                &code_spec,
            )
            .expect("code contract");
        let certificate = ledger
            .query_claim_distinction("smart")
            .expect("natural claim joins code contract");
        assert_eq!(certificate.prose.projection, Projection::Prose);
        assert_eq!(certificate.code.projection, Projection::Code);
        assert!(
            certificate
                .connector
                .common_atoms
                .iter()
                .any(|atom| atom.contains("0.subject=anne"))
        );
        assert!(
            certificate
                .connector
                .common_atoms
                .iter()
                .any(|atom| atom.contains("0.object=smart"))
        );
        assert!(ledger.replay_claim(&certificate));
        let mut changed = ledger.clone();
        changed
            .add_code_spec(
                "src/lib.rs",
                "line 1",
                &source_digest("changed"),
                "anne_smart",
                "Anne is smart.",
                &code_spec,
            )
            .expect("changed code contract");
        assert!(!changed.replay_claim(&certificate));
    }
}
