//! Model-only definition answers over stored domain records.

use super::{
    DOMAIN_TIER_INFERRED, DomainLaw, DomainModel, DomainRecord, DomainScope, normalize_id,
    strip_article,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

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
    let law_mirrors: Vec<Value> = record
        .laws
        .iter()
        .map(|law| {
            json!({
                "law": law.name,
                "scope": law.scope_label(),
                "falsifier": law.falsifier(),
            })
        })
        .collect();
    let revision_triggers: Vec<String> = record.laws.iter().map(DomainLaw::falsifier).collect();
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
            "scope": law_mirrors,
            "revision_triggers": revision_triggers,
            "basis": "model-derived",
            "tier": DOMAIN_TIER_INFERRED,
            "model_id": model.model_id,
            "support": support,
        },
        "support": support,
    });
    DomainAnswer::Answered { json, text }
}
