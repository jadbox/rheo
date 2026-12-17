//! Resolve attested domain findings into the shared document planner's
//! `DocumentFinding` vocabulary. Text is synthesized from model records (terms,
//! relations, laws, fingerprints); exact source spans come from the domain
//! ledger and attached library hits. No source prose is copied.

use crate::domain::{ClaimSpan, DomainModel, DomainRecord};
use crate::finding::{Finding, LibraryDocument, attach_library_spans};
use rheo_reason::canonical::fnv1a64;
use rheo_reason::form_document::DocumentFinding;
use rheo_reason::form_phrase::{
    humanize_identifier, join_series, sentence, verbalize_atom, verbalize_rule, with_article,
};
use rheo_reason::form_spec::{FormTier, SlotKind};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedDocumentTopic {
    pub query: String,
    /// Canonical finding key used as the topic on every finding.
    pub canonical: String,
    pub label: String,
    pub matched: bool,
    pub findings: Vec<DocumentFinding>,
}

fn tier_of(tier: &str) -> FormTier {
    match plugin_api::Tier::from_label(tier) {
        Some(plugin_api::Tier::Observed | plugin_api::Tier::Declared) => FormTier::Observed,
        _ => FormTier::Inferred,
    }
}

fn span_text(span: &ClaimSpan) -> String {
    format!("{}#{}", span.source, span.locator)
}

fn finding_id(prefix: &str, text: &str) -> String {
    format!("{prefix}_{:016x}", fnv1a64(text.as_bytes()))
}

#[allow(clippy::too_many_arguments)]
fn push_finding(
    out: &mut Vec<DocumentFinding>,
    seen: &mut BTreeSet<String>,
    topic: &str,
    prefix: &str,
    kind: SlotKind,
    cluster: String,
    text: String,
    span: Option<String>,
    tier: FormTier,
) {
    let text = text.trim().to_string();
    let key = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    if key.is_empty() || !seen.insert(key) {
        return;
    }
    out.push(DocumentFinding {
        id: finding_id(prefix, &text),
        topic: topic.to_string(),
        kind,
        text,
        span,
        tier,
        cluster: Some(cluster),
    });
}

fn predicate_kinds(model: &DomainModel) -> BTreeMap<String, String> {
    let mut kinds = BTreeMap::new();
    for term in &model.terms {
        if term.kind != "conflict" {
            kinds
                .entry(term.name.clone())
                .or_insert_with(|| term.kind.clone());
        }
    }
    kinds
}

fn domain_cluster_name(
    finding: &Finding,
    scope_domains: &BTreeSet<String>,
    domain_names: &BTreeMap<String, String>,
    canonical: &str,
) -> String {
    finding
        .domains
        .iter()
        .filter(|domain| scope_domains.is_empty() || scope_domains.contains(*domain))
        .find_map(|domain| domain_names.get(domain))
        .cloned()
        .unwrap_or_else(|| canonical.to_string())
}

fn fingerprint_rank(kind: &str) -> u8 {
    match kind {
        "rule" | "equation" | "law" => 0,
        "claim" => 1,
        _ => 2,
    }
}

fn is_meta_kind(kind: &str) -> bool {
    matches!(
        kind,
        "relation" | "property" | "entity" | "expression" | "branch" | "law" | "variable" | "term"
    )
}

fn finding_kind(finding: &Finding) -> SlotKind {
    match finding.kind.as_str() {
        "rule" | "equation" | "law" => SlotKind::Claim,
        _ => SlotKind::Evidence,
    }
}

fn finding_text(finding: &Finding, predicate_kinds: &BTreeMap<String, String>) -> String {
    let key = finding.key.trim().trim_end_matches('.');
    match finding.kind.as_str() {
        "rule" | "law" | "equation" => verbalize_rule(key, predicate_kinds)
            .or_else(|| verbalize_atom(key, predicate_kinds))
            .map(sentence)
            .unwrap_or_else(|| sentence(format!("Rule: {key}."))),
        _ => verbalize_atom(key, predicate_kinds)
            .map(sentence)
            .unwrap_or_else(|| sentence(format!("It is attested that {key}."))),
    }
}

fn push_domain_record(
    out: &mut Vec<DocumentFinding>,
    seen: &mut BTreeSet<String>,
    topic: &str,
    domain: &DomainRecord,
    fingerprints: &BTreeSet<String>,
    predicate_kinds: &BTreeMap<String, String>,
    library_span: Option<String>,
) {
    let domain_span = domain
        .provenance
        .first()
        .map(|provenance| format!("{}#{}", provenance.source, provenance.locator));
    let label = if domain.display.trim().is_empty() {
        humanize_identifier(&domain.name)
    } else {
        humanize_identifier(&domain.display)
    };
    let tier = tier_of(&domain.tier);
    let kind = humanize_identifier(&domain.kind);
    let concept_kinds: BTreeMap<&str, &str> = domain
        .concepts
        .iter()
        .map(|concept| (concept.name.as_str(), concept.kind.as_str()))
        .collect();
    let components: Vec<String> = domain
        .relations
        .iter()
        .filter(|relation| relation.kind == "has_component")
        .map(|relation| {
            let to = humanize_identifier(&relation.to);
            match concept_kinds.get(relation.to.as_str()) {
                Some(component_kind)
                    if humanize_identifier(component_kind) != to.to_ascii_lowercase() =>
                {
                    format!("{to} ({})", humanize_identifier(component_kind))
                }
                _ => to,
            }
        })
        .collect();
    let definition = if components.is_empty() {
        sentence(format!("{label} is {}.", with_article(&kind)))
    } else {
        // A document definition is prose, not a full inventory: cap the list so
        // a large domain cannot exceed a document atom's binding bound.
        const MAX_COMPONENTS: usize = 12;
        let listed = if components.len() > MAX_COMPONENTS {
            let mut listed = components[..MAX_COMPONENTS].to_vec();
            listed.push(format!("{} more", components.len() - MAX_COMPONENTS));
            listed
        } else {
            components.clone()
        };
        sentence(format!(
            "{label} is {} with components {}.",
            with_article(&kind),
            join_series(&listed)
        ))
    };
    let structure_cluster = format!("domain:{}:structure", domain.name);
    push_finding(
        out,
        seen,
        topic,
        "domain",
        SlotKind::Claim,
        structure_cluster.clone(),
        definition,
        library_span.or_else(|| domain_span.clone()),
        tier,
    );
    let mut relations: Vec<&crate::domain::DomainRelation> = domain
        .relations
        .iter()
        .filter(|relation| relation.kind != "has_component")
        .collect();
    relations.sort_by_key(|relation| match relation.kind.as_str() {
        "specializes" => 0,
        _ => 1,
    });
    for relation in relations {
        let from = if relation.from == domain.name {
            label.clone()
        } else {
            humanize_identifier(&relation.from)
        };
        let to = humanize_identifier(&relation.to);
        let text = match relation.kind.as_str() {
            "specializes" => sentence(format!("{from} specializes {to}.")),
            other => sentence(format!("{from} {} {to}.", humanize_identifier(other))),
        };
        push_finding(
            out,
            seen,
            topic,
            "relation",
            SlotKind::Claim,
            structure_cluster.clone(),
            text,
            domain_span.clone(),
            tier,
        );
    }
    for signature in &domain.signatures {
        push_finding(
            out,
            seen,
            topic,
            "signature",
            SlotKind::Claim,
            structure_cluster.clone(),
            sentence(format!(
                "{label} provides {}({}) -> {}.",
                signature.name,
                signature.inputs.join(", "),
                signature.output
            )),
            domain_span.clone(),
            tier,
        );
    }
    let claims_cluster = format!("domain:{}:claims", domain.name);
    for law in &domain.laws {
        if fingerprints.contains(law.formula.trim()) {
            continue;
        }
        let text = verbalize_rule(&law.formula, predicate_kinds)
            .map(sentence)
            .unwrap_or_else(|| {
                sentence(format!(
                    "{}: {}.",
                    humanize_identifier(&law.kind),
                    law.formula.trim().trim_end_matches('.')
                ))
            });
        push_finding(
            out,
            seen,
            topic,
            "law",
            SlotKind::Claim,
            claims_cluster.clone(),
            text,
            domain_span.clone(),
            tier,
        );
    }
}

/// Resolve `query` against the domain model and attach exact spans from the
/// model ledger and the supplied library documents. Findings are emitted in
/// semantic cluster order (structure, claims/laws, related terms), never by
/// alphabetical text sort. An unmatched query returns `matched: false`.
pub fn resolve_document_topic(
    model: &DomainModel,
    query: &str,
    documents: &[LibraryDocument],
) -> ResolvedDocumentTopic {
    let query = query.trim().to_string();
    let matches = model.lookup_findings(&query);
    let top = matches.first().cloned();
    let matched = top.is_some();
    let canonical = top
        .as_ref()
        .map(|finding| finding.key.clone())
        .unwrap_or_else(|| query.to_ascii_lowercase().replace(' ', "_"));
    let label = model
        .domains
        .iter()
        .find(|domain| domain.name == canonical)
        .map(|domain| {
            if domain.display.trim().is_empty() {
                humanize_identifier(&domain.name)
            } else {
                domain.display.clone()
            }
        })
        .unwrap_or_else(|| humanize_identifier(&canonical));
    if !matched {
        return ResolvedDocumentTopic {
            query,
            canonical,
            label,
            matched: false,
            findings: Vec::new(),
        };
    }
    let scope_domains: BTreeSet<String> = top
        .as_ref()
        .map(|finding| finding.domains.iter().cloned().collect())
        .unwrap_or_default();
    let mut related: Vec<Finding> = model
        .findings()
        .into_iter()
        .filter(|finding| {
            scope_domains.is_empty()
                || finding
                    .domains
                    .iter()
                    .any(|domain| scope_domains.contains(domain))
        })
        .collect();
    if let Some(top) = &top
        && !related.iter().any(|finding| finding.id == top.id)
    {
        related.push(top.clone());
    }
    attach_library_spans(&mut related, documents);
    let library_span = related
        .iter()
        .find(|finding| finding.form == "term" && finding.key == canonical)
        .and_then(|finding| {
            finding
                .spans
                .iter()
                .find(|span| span.source.starts_with("library:"))
        })
        .map(span_text);
    let fingerprints: BTreeSet<String> = related
        .iter()
        .filter(|finding| finding.form != "term")
        .map(|finding| finding.key.trim().to_string())
        .collect();
    let domain_names: BTreeMap<String, String> = model
        .domains
        .iter()
        .map(|domain| (domain.id.clone(), domain.name.clone()))
        .collect();
    let predicate_kinds = predicate_kinds(model);
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut domains: Vec<&DomainRecord> = model
        .domains
        .iter()
        .filter(|domain| {
            !model.is_retracted(&domain.id)
                && (scope_domains.is_empty() || scope_domains.contains(&domain.id))
        })
        .collect();
    domains.sort_by(|left, right| {
        let left_rank = usize::from(left.name != canonical);
        let right_rank = usize::from(right.name != canonical);
        left_rank
            .cmp(&right_rank)
            .then_with(|| left.name.cmp(&right.name))
    });
    for domain in &domains {
        push_domain_record(
            &mut out,
            &mut seen,
            &canonical,
            domain,
            &fingerprints,
            &predicate_kinds,
            library_span.clone(),
        );
    }
    let mut claims: Vec<&Finding> = related
        .iter()
        .filter(|finding| {
            finding.form != "term" && finding.status != "conflict" && finding.kind != "conflict"
        })
        .collect();
    claims.sort_by_key(|finding| (fingerprint_rank(&finding.kind), finding.key.clone()));
    for finding in claims {
        let text = finding_text(finding, &predicate_kinds);
        let kind = finding_kind(finding);
        let cluster = format!(
            "domain:{}:claims",
            domain_cluster_name(finding, &scope_domains, &domain_names, &canonical)
        );
        let span = finding
            .spans
            .iter()
            .find(|span| span.source.starts_with("library:"))
            .or_else(|| finding.spans.first())
            .map(span_text);
        push_finding(
            &mut out,
            &mut seen,
            &canonical,
            "finding",
            kind,
            cluster,
            text,
            span,
            tier_of(&finding.tier),
        );
    }
    let mut terms: Vec<&Finding> = related
        .iter()
        .filter(|finding| {
            finding.form == "term" && finding.status != "conflict" && finding.kind != "conflict"
        })
        .collect();
    terms.sort_by(|left, right| left.key.cmp(&right.key));
    for finding in terms {
        if finding.key == canonical
            || is_meta_kind(&finding.kind)
            || humanize_identifier(&finding.key) == humanize_identifier(&finding.kind)
        {
            continue;
        }
        let text = sentence(format!(
            "{} is {}.",
            humanize_identifier(&finding.key),
            with_article(&humanize_identifier(&finding.kind))
        ));
        let kind = SlotKind::Claim;
        let cluster = format!(
            "domain:{}:terms",
            domain_cluster_name(finding, &scope_domains, &domain_names, &canonical)
        );
        let span = finding.spans.first().map(span_text);
        push_finding(
            &mut out,
            &mut seen,
            &canonical,
            "finding",
            kind,
            cluster,
            text,
            span,
            tier_of(&finding.tier),
        );
    }
    ResolvedDocumentTopic {
        query,
        canonical,
        label,
        matched: true,
        findings: out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        Concept, DOMAIN_TIER_INFERRED, DomainFact, DomainLaw, DomainModel, DomainProvenance,
        DomainRecord, DomainRelation, DomainScope,
    };
    use rheo_reason::form_document::{parse_document, plan_document, render_document};
    use rheo_reason::form_guide::parse_guide;
    use rheo_reason::form_spec::{FormCatalog, PlanGoal};
    use rheo_reason::learned::LearnedContext;

    const GUIDE: &str = r#"# Writing Shapes
license: CC-BY-4.0

```rheo-form paragraph
slots: claim: claim required, evidence: span* required, explanation: explanation optional
requires: claim.required
order: claim -> evidence -> explanation
grounding: claim => finding; span => source-span
renderer: paragraph_default
```
"#;

    fn test_pack(
        concepts: &[Concept],
        laws: &[DomainLaw],
        facts: &[DomainFact],
        provenance: &DomainProvenance,
    ) -> (String, u64) {
        use rheo_reason::domain_pack::{
            DomainPack, Fact as PackFact, PackParts, Relation as PackRelation, RuleDecl,
            Term as PackTerm,
        };
        let span = format!("{}:{}", provenance.source, provenance.locator);
        let terms: Vec<PackTerm> = concepts
            .iter()
            .map(|concept| PackTerm {
                name: concept.name.clone(),
                kind: concept.kind.clone(),
                span: span.clone(),
            })
            .collect();
        let relations: Vec<PackRelation> = [
            "has_component",
            "specializes",
            "vector",
            "element_of",
            "square_law",
        ]
        .iter()
        .map(|name| PackRelation {
            name: (*name).to_string(),
            arity: if *name == "vector" || *name == "square_law" {
                1
            } else {
                2
            },
            span: span.clone(),
        })
        .collect();
        let pack_facts: Vec<PackFact> = facts
            .iter()
            .map(|fact| PackFact {
                pred: fact.pred.clone(),
                args: fact.args.clone(),
                span: span.clone(),
            })
            .collect();
        let rules: Vec<RuleDecl> = laws
            .iter()
            .map(|law| RuleDecl {
                text: law.formula.clone(),
                span: span.clone(),
                premise: String::new(),
                conclusion: String::new(),
            })
            .collect();
        let pack = DomainPack::compile_parts(
            "domain-clifford_algebra",
            &PackParts {
                terms: &terms,
                relations: &relations,
                facts: &pack_facts,
                rules: &rules,
                ..PackParts::default()
            },
        )
        .expect("test pack");
        (pack.to_text(), pack.hash)
    }

    fn model() -> DomainModel {
        let provenance = DomainProvenance {
            source: "blessed:clifford-algebra".to_string(),
            source_hash: "hash-model".to_string(),
            kind: "blessed".to_string(),
            locator: "pack:1".to_string(),
            license: "curated".to_string(),
        };
        let concepts = vec![
            Concept {
                name: "clifford_algebra".to_string(),
                kind: "algebraic_structure".to_string(),
            },
            Concept {
                name: "carrier".to_string(),
                kind: "vector_space".to_string(),
            },
            Concept {
                name: "quadratic_form".to_string(),
                kind: "quadratic_form".to_string(),
            },
            Concept {
                name: "scalar".to_string(),
                kind: "field".to_string(),
            },
            Concept {
                name: "vector".to_string(),
                kind: "type".to_string(),
            },
        ];
        let relations = vec![
            DomainRelation {
                kind: "has_component".to_string(),
                from: "clifford_algebra".to_string(),
                to: "carrier".to_string(),
            },
            DomainRelation {
                kind: "has_component".to_string(),
                from: "clifford_algebra".to_string(),
                to: "quadratic_form".to_string(),
            },
            DomainRelation {
                kind: "specializes".to_string(),
                from: "clifford_algebra".to_string(),
                to: "algebraic_structure".to_string(),
            },
        ];
        let laws = vec![DomainLaw {
            name: "square_law".to_string(),
            formula: "square_law(?x) :- vector(?x), element_of(?x, carrier)".to_string(),
            kind: "rule".to_string(),
        }];
        let facts = vec![
            DomainFact {
                pred: "vector".to_string(),
                args: vec!["v".to_string()],
            },
            DomainFact {
                pred: "element_of".to_string(),
                args: vec!["v".to_string(), "carrier".to_string()],
            },
        ];
        let (pack_text, pack_hash) = test_pack(&concepts, &laws, &facts, &provenance);
        let mut record = DomainRecord {
            id: String::new(),
            name: "clifford_algebra".to_string(),
            display: "clifford algebra".to_string(),
            kind: "algebraic_structure".to_string(),
            concepts,
            signatures: Vec::new(),
            laws,
            relations,
            facts,
            pack_name: "domain-clifford_algebra".to_string(),
            pack_text,
            pack_hash,
            tier: DOMAIN_TIER_INFERRED.to_string(),
            scope: DomainScope::Shared,
            provenance: vec![provenance],
            licensed_quotes: Vec::new(),
            admission: None,
            expectation_id: "expectation_1".to_string(),
            receipt_id: "receipt_1".to_string(),
        };
        record.id = record.compute_id();
        let mut model = DomainModel::empty();
        model.domains.push(record);
        model.normalize();
        model.model_id = model.compute_id();
        model
    }

    fn catalog() -> FormCatalog {
        let pack = parse_guide(GUIDE, Some("guide.md")).expect("guide");
        let mut catalog = FormCatalog::from_context(&LearnedContext::default());
        catalog
            .add_guide(pack.id(), pack.digest, pack.forms)
            .expect("catalog");
        catalog
    }

    #[test]
    fn resolver_synthesizes_grounded_findings_with_exact_spans_and_three_paragraph_plan() {
        let model = model();
        let docs = vec![LibraryDocument {
            source: "library:clifford.md".to_string(),
            source_hash: "hash-book".to_string(),
            text: "Clifford algebra joins reflections into one product.\n".to_string(),
        }];
        let resolved = resolve_document_topic(&model, "Clifford math", &docs);
        assert!(resolved.matched, "{resolved:?}");
        assert_eq!(resolved.canonical, "clifford_algebra");
        assert_eq!(resolved.label, "clifford algebra");
        assert!(resolved.findings.len() >= 6, "{}", resolved.findings.len());
        assert!(
            resolved
                .findings
                .iter()
                .all(|finding| finding.topic == "clifford_algebra")
        );
        assert!(
            resolved
                .findings
                .iter()
                .all(|finding| finding.span.is_some())
        );
        assert!(resolved.findings.iter().any(|finding| {
            finding
                .span
                .as_deref()
                .is_some_and(|span| span.starts_with("library:clifford.md#line:"))
        }));
        assert!(resolved.findings.iter().any(|finding| {
            finding
                .span
                .as_deref()
                .is_some_and(|span| span.starts_with("blessed:clifford-algebra#pack:1"))
        }));
        assert!(
            resolved
                .findings
                .iter()
                .any(|finding| finding.kind == SlotKind::Evidence)
        );
        assert!(
            resolved
                .findings
                .iter()
                .all(|finding| finding.cluster.is_some())
        );
        assert!(
            resolved.findings[0]
                .text
                .starts_with("Clifford algebra is an algebraic structure with components"),
            "{}",
            resolved.findings[0].text
        );
        assert!(resolved.findings.iter().any(|finding| {
            finding
                .text
                .starts_with("For every vector x, if x is an element of carrier")
        }));
        assert!(
            !resolved
                .findings
                .iter()
                .any(|finding| finding.text.contains("has kind relation")),
            "{:?}",
            resolved
                .findings
                .iter()
                .map(|finding| &finding.text)
                .collect::<Vec<_>>()
        );

        let goal = PlanGoal::new("generate")
            .shape("paragraph")
            .topic(resolved.canonical.clone())
            .count(3);
        let plan = plan_document(&goal, &catalog(), &resolved.findings).expect("three paragraphs");
        assert_eq!(plan.instances.len(), 3);
        let text = render_document(&plan).expect("render");
        let receipt = parse_document(&text, &plan.form, &plan.demand, 3);
        assert!(receipt.ok, "{receipt:?}\n{text}");
        assert_eq!(receipt.slots.get("claim"), Some(&3));
        assert!(!receipt.slots.contains_key("explanation"), "{text}");
        let definition = text
            .find("Clifford algebra is an algebraic structure")
            .expect("definition");
        let rule = text.find("For every vector x").expect("rule");
        let term = text.find("Carrier is a vector space.").expect("term");
        assert!(definition < rule && rule < term, "{text}");
    }

    #[test]
    fn unresolved_topic_is_named_and_empty() {
        let model = model();
        let resolved = resolve_document_topic(&model, "unrelated subject", &[]);
        assert!(!resolved.matched);
        assert!(resolved.findings.is_empty());
    }
}
