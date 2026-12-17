//! Resolve attested domain findings into the shared document planner's
//! `DocumentFinding` vocabulary. Text is synthesized from model records (terms,
//! relations, laws, fingerprints); exact source spans come from the domain
//! ledger and attached library hits. No source prose is copied.

use crate::domain::{ClaimSpan, DOMAIN_TIER_DECLARED, DomainModel, DomainRecord};
use crate::finding::{Finding, LibraryDocument, attach_library_spans};
use rheo_reason::canonical::fnv1a64;
use rheo_reason::form_document::DocumentFinding;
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

fn humanize(text: &str) -> String {
    text.trim()
        .replace('_', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn with_article(kind: &str) -> String {
    let first = kind.chars().next().unwrap_or_default().to_ascii_lowercase();
    if matches!(first, 'a' | 'e' | 'i' | 'o' | 'u') {
        format!("an {kind}")
    } else {
        format!("a {kind}")
    }
}

fn tier_of(tier: &str) -> FormTier {
    match tier {
        "Observed" => FormTier::Observed,
        DOMAIN_TIER_DECLARED => FormTier::Observed,
        _ => FormTier::Inferred,
    }
}

fn span_text(span: &ClaimSpan) -> String {
    format!("{}#{}", span.source, span.locator)
}

fn finding_id(prefix: &str, text: &str) -> String {
    format!("{prefix}_{:016x}", fnv1a64(text.as_bytes()))
}

fn push_finding(
    out: &mut BTreeMap<String, DocumentFinding>,
    topic: &str,
    prefix: &str,
    kind: SlotKind,
    text: String,
    span: Option<String>,
    tier: FormTier,
) {
    let key = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    if key.is_empty() {
        return;
    }
    out.entry(key).or_insert_with(|| DocumentFinding {
        id: finding_id(prefix, &text),
        topic: topic.to_string(),
        kind,
        text,
        span,
        tier,
    });
}

fn sentence(mut text: String) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut chars = trimmed.chars();
    if let Some(first) = chars.next() {
        text = format!("{}{}", first.to_ascii_uppercase(), chars.as_str());
    } else {
        text = trimmed.to_string();
    }
    if !text.ends_with(['.', '!', '?', ':', ';']) {
        text.push('.');
    }
    text
}

fn finding_text(finding: &Finding) -> String {
    let key = finding.key.trim().trim_end_matches('.');
    if finding.form == "term" {
        let kind = humanize(&finding.kind);
        if matches!(finding.kind.as_str(), "relation" | "property" | "entity") {
            return sentence(format!("The term {} has kind {kind}.", finding.key.trim()));
        }
        return sentence(format!(
            "{} is {}.",
            humanize(&finding.key),
            with_article(&kind)
        ));
    }
    match finding.kind.as_str() {
        "rule" => {
            let name = key
                .split(|ch: char| ch == '(' || ch.is_whitespace())
                .next()
                .unwrap_or("")
                .trim();
            if name.is_empty() {
                sentence(format!("Rule: {key}."))
            } else {
                sentence(format!("The {} rule states: {key}.", humanize(name)))
            }
        }
        "equation" => sentence(format!("Equation: {key}.")),
        "law" => sentence(format!("Law: {key}.")),
        "claim" => sentence(format!("It is attested that {key}.")),
        _ => sentence(format!("{}: {key}.", capitalized(&humanize(&finding.form)))),
    }
}

fn finding_kind(finding: &Finding) -> SlotKind {
    match finding.kind.as_str() {
        "rule" | "equation" | "law" => SlotKind::Evidence,
        _ => SlotKind::Claim,
    }
}

fn push_domain_record(
    out: &mut BTreeMap<String, DocumentFinding>,
    topic: &str,
    domain: &DomainRecord,
    fingerprints: &BTreeSet<String>,
) {
    let span = domain
        .provenance
        .first()
        .map(|provenance| format!("{}#{}", provenance.source, provenance.locator));
    let label = if domain.display.trim().is_empty() {
        humanize(&domain.name)
    } else {
        humanize(&domain.display)
    };
    let tier = tier_of(&domain.tier);
    let kind = humanize(&domain.kind);
    push_finding(
        out,
        topic,
        "domain",
        SlotKind::Claim,
        sentence(format!("{label} is {}.", with_article(&kind))),
        span.clone(),
        tier,
    );
    let concept_kinds: BTreeMap<&str, &str> = domain
        .concepts
        .iter()
        .map(|concept| (concept.name.as_str(), concept.kind.as_str()))
        .collect();
    for relation in &domain.relations {
        let from = if relation.from == domain.name {
            label.clone()
        } else {
            humanize(&relation.from)
        };
        let to = humanize(&relation.to);
        let text = match relation.kind.as_str() {
            "has_component" => match concept_kinds.get(relation.to.as_str()) {
                Some(component_kind) if humanize(component_kind) != to => sentence(format!(
                    "{from} has component {to} ({}).",
                    humanize(component_kind)
                )),
                _ => sentence(format!("{from} has component {to}.")),
            },
            "specializes" => sentence(format!("{from} specializes {to}.")),
            other => sentence(format!("{from} {} {to}.", humanize(other))),
        };
        push_finding(
            out,
            topic,
            "relation",
            SlotKind::Claim,
            text,
            span.clone(),
            tier,
        );
    }
    for signature in &domain.signatures {
        push_finding(
            out,
            topic,
            "signature",
            SlotKind::Claim,
            sentence(format!(
                "{label} provides {}({}) -> {}.",
                signature.name,
                signature.inputs.join(", "),
                signature.output
            )),
            span.clone(),
            tier,
        );
    }
    for law in &domain.laws {
        if fingerprints.contains(law.formula.trim()) {
            continue;
        }
        push_finding(
            out,
            topic,
            "law",
            SlotKind::Evidence,
            sentence(format!(
                "{}: {}.",
                capitalized(&humanize(&law.kind)),
                law.formula.trim().trim_end_matches('.')
            )),
            span.clone(),
            tier,
        );
    }
}

/// Resolve `query` against the domain model and attach exact spans from the
/// model ledger and the supplied library documents. An unmatched query returns
/// `matched: false` with no findings; callers turn that into a named refusal.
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
                humanize(&domain.name)
            } else {
                domain.display.clone()
            }
        })
        .unwrap_or_else(|| humanize(&canonical));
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
    let fingerprints: BTreeSet<String> = related
        .iter()
        .filter(|finding| finding.form != "term")
        .map(|finding| finding.key.trim().to_string())
        .collect();
    let mut out = BTreeMap::new();
    for finding in &related {
        if finding.status == "conflict" || finding.kind == "conflict" {
            continue;
        }
        let text = finding_text(finding);
        let prefer_library = finding.form != "term" || finding.key == canonical;
        let span = finding
            .spans
            .iter()
            .find(|span| prefer_library && span.source.starts_with("library:"))
            .or_else(|| finding.spans.first())
            .map(span_text);
        let kind = finding_kind(finding);
        let tier = tier_of(&finding.tier);
        push_finding(&mut out, &canonical, "finding", kind, text, span, tier);
    }
    if !scope_domains.is_empty() {
        for domain in &model.domains {
            if model.is_retracted(&domain.id) || !scope_domains.contains(&domain.id) {
                continue;
            }
            push_domain_record(&mut out, &canonical, domain, &fingerprints);
        }
    }
    ResolvedDocumentTopic {
        query,
        canonical,
        label,
        matched: true,
        findings: out.into_values().collect(),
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
slots: claim: claim required, evidence: span* required, explanation: claim optional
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
    }

    #[test]
    fn unresolved_topic_is_named_and_empty() {
        let model = model();
        let resolved = resolve_document_topic(&model, "unrelated subject", &[]);
        assert!(!resolved.matched);
        assert!(resolved.findings.is_empty());
    }
}
