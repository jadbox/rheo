//! Canonical finding projection: one answer unit over learned domain terms,
//! claim/rule/equation fingerprints, and exact ledger spans. The library,
//! shape/form model, and domain model project into findings instead of owning
//! separate answer authorities.

use crate::domain::{ClaimSpan, DomainModel};
use crate::learn::{canonical_json, short_digest};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub form: String,
    pub key: String,
    pub kind: String,
    pub status: String,
    pub tier: String,
    pub support: usize,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub spans: Vec<ClaimSpan>,
    #[serde(default)]
    pub conflict_receipts: Vec<String>,
}

impl Finding {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        form: &str,
        key: &str,
        kind: &str,
        status: &str,
        tier: &str,
        support: usize,
        sources: Vec<String>,
        domains: Vec<String>,
        aliases: Vec<String>,
        spans: Vec<ClaimSpan>,
        conflict_receipts: Vec<String>,
    ) -> Self {
        let id = format!(
            "finding_{}",
            short_digest(&canonical_json(&json!({
                "form": form,
                "key": key,
            })))
        );
        Self {
            id,
            form: form.to_string(),
            key: key.to_string(),
            kind: kind.to_string(),
            status: status.to_string(),
            tier: tier.to_string(),
            support,
            sources,
            domains,
            aliases,
            spans,
            conflict_receipts,
        }
    }

    fn phrases(&self) -> Vec<String> {
        let mut phrases = Vec::new();
        phrases.push(self.key.replace('_', " "));
        for alias in &self.aliases {
            phrases.push(alias.replace('_', " "));
        }
        phrases
    }
}

fn domain_tier(model: &DomainModel, domains: &[String]) -> String {
    if domains.is_empty() {
        return crate::domain::DOMAIN_TIER_INFERRED.to_string();
    }
    let declared = domains.iter().all(|id| {
        model
            .domains
            .iter()
            .find(|domain| domain.id == *id)
            .is_some_and(|domain| domain.tier == crate::domain::DOMAIN_TIER_DECLARED)
    });
    if declared {
        crate::domain::DOMAIN_TIER_DECLARED.to_string()
    } else {
        crate::domain::DOMAIN_TIER_INFERRED.to_string()
    }
}

pub fn build_findings(model: &DomainModel) -> Vec<Finding> {
    let mut findings = Vec::new();
    for term in &model.terms {
        let conflicts: Vec<String> = model
            .conflict_receipts
            .iter()
            .filter(|receipt| {
                receipt.subject == term.name
                    || receipt.witness.contains(&format!(":{}:", term.name))
            })
            .map(|receipt| receipt.id.clone())
            .collect();
        let status = if term.kind == "conflict" || !conflicts.is_empty() {
            "conflict"
        } else {
            "admitted"
        };
        let spans = crate::domain::term_spans(
            &model.domains,
            &model.retracted,
            &model.evidence,
            term,
        );
        findings.push(Finding::new(
            "term",
            &term.name,
            &term.kind,
            status,
            &domain_tier(model, &term.domains),
            term.support,
            term.sources.clone(),
            term.domains.clone(),
            term.aliases.clone(),
            spans,
            conflicts,
        ));
    }
    for fingerprint in &model.fingerprints {
        let conflicts: Vec<String> = model
            .conflict_receipts
            .iter()
            .filter(|receipt| receipt.subject == fingerprint.template)
            .map(|receipt| receipt.id.clone())
            .collect();
        let status = if !conflicts.is_empty() {
            "conflict"
        } else {
            "admitted"
        };
        findings.push(Finding::new(
            &fingerprint.kind,
            &fingerprint.template,
            &fingerprint.kind,
            status,
            &domain_tier(model, &fingerprint.domains),
            fingerprint.support,
            fingerprint.sources.clone(),
            fingerprint.domains.clone(),
            Vec::new(),
            fingerprint.spans.clone(),
            conflicts,
        ));
    }
    findings.sort();
    findings.dedup();
    findings
}

pub fn question_key(query: &str) -> String {
    normalize_question(query)
}

fn normalize_question(query: &str) -> String {
    let mut text = query.trim().to_ascii_lowercase();
    loop {
        let before = text.clone();
        for prefix in [
            "what is ",
            "what are ",
            "what was ",
            "define ",
            "definition of ",
            "the ",
            "a ",
            "an ",
        ] {
            if let Some(rest) = text.strip_prefix(prefix) {
                text = rest.trim().to_string();
            }
        }
        if text == before {
            break;
        }
    }
    text.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != ' ')
        .to_string()
}

fn phrase_score(query: &str, phrase: &str) -> u32 {
    let phrase = phrase.trim();
    if phrase.is_empty() {
        return 0;
    }
    if query == phrase {
        return 1_000;
    }
    let padded_query = format!(" {query} ");
    let padded_phrase = format!(" {phrase} ");
    if padded_query.contains(&padded_phrase) {
        return 800;
    }
    let query_tokens: BTreeSet<&str> = query.split_whitespace().collect();
    let phrase_tokens: BTreeSet<&str> = phrase.split_whitespace().collect();
    if phrase_tokens.is_empty() || query_tokens.is_empty() {
        return 0;
    }
    let shared = query_tokens.intersection(&phrase_tokens).count();
    if shared == 0 {
        return 0;
    }
    let coverage = shared * 100 / phrase_tokens.len();
    if coverage >= 50 {
        coverage.min(99) as u32
    } else {
        0
    }
}

pub fn lookup_findings(model: &DomainModel, query: &str) -> Vec<Finding> {
    let normalized = normalize_question(query);
    if normalized.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(u32, Finding)> = build_findings(model)
        .into_iter()
        .filter_map(|finding| {
            let best = finding
                .phrases()
                .iter()
                .map(|phrase| phrase_score(&normalized, phrase))
                .max()
                .unwrap_or(0);
            (best > 0).then_some((best, finding))
        })
        .collect();
    scored.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| right.1.support.cmp(&left.1.support))
            .then_with(|| left.1.form.cmp(&right.1.form))
            .then_with(|| left.1.key.cmp(&right.1.key))
    });
    scored.into_iter().map(|(_, finding)| finding).collect()
}

pub const MAX_FINDING_SPANS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryDocument {
    pub source: String,
    pub source_hash: String,
    pub text: String,
}

fn finding_phrases(finding: &Finding) -> Vec<String> {
    let mut phrases = finding.phrases();
    if let Some(open) = finding.key.find('(')
        && let Some(inner) = finding.key[open + 1..].strip_suffix(')')
        && !inner.contains(',')
        && !inner.contains('(')
    {
        phrases.push(inner.replace('_', " "));
    }
    phrases
}

fn contains_phrase(line: &str, phrase: &str) -> bool {
    let line = line.to_ascii_lowercase();
    let phrase = phrase.trim().to_ascii_lowercase();
    if phrase.is_empty() {
        return false;
    }
    let bytes = line.as_bytes();
    let mut from = 0usize;
    while let Some(at) = line[from..].find(&phrase) {
        let start = from + at;
        let end = start + phrase.len();
        let before_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
        let after_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
        from = end;
        if from >= line.len() {
            break;
        }
    }
    false
}

/// Attach exact line spans from library documents to findings. One witness per
/// document per finding is enough: form, not magnitude, and the span stays
/// exact. Returns the number of spans added.
pub fn attach_library_spans(
    findings: &mut [Finding],
    documents: &[LibraryDocument],
) -> usize {
    let mut added = 0usize;
    for finding in findings.iter_mut() {
        let phrases = finding_phrases(finding);
        if phrases.is_empty() {
            continue;
        }
        let mut new_spans = BTreeSet::new();
        for document in documents {
            for (index, line) in document.text.lines().enumerate() {
                if !phrases.iter().any(|phrase| contains_phrase(line, phrase)) {
                    continue;
                }
                new_spans.insert(ClaimSpan {
                    source: document.source.clone(),
                    source_hash: document.source_hash.clone(),
                    locator: format!("line:{}", index + 1),
                    domain_id: "library".to_string(),
                });
                break;
            }
        }
        let existing_spans: BTreeSet<ClaimSpan> = finding.spans.iter().cloned().collect();
        for span in new_spans {
            if finding.spans.len() >= MAX_FINDING_SPANS {
                break;
            }
            if existing_spans.contains(&span) || finding.spans.contains(&span) {
                continue;
            }
            finding.spans.push(span);
            added += 1;
        }
        let mut sources: BTreeSet<String> =
            finding.spans.iter().map(|span| span.source.clone()).collect();
        sources.extend(finding.sources.iter().cloned());
        finding.sources = sources.into_iter().collect();
        finding.support = finding.sources.len();
        finding.spans.sort();
        finding.spans.dedup();
    }
    added
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FormEfficacy {
    pub scheme: String,
    pub shapes: usize,
    pub supported_shapes: usize,
    pub surface_cues: usize,
    pub findings: usize,
    pub finding_support: usize,
    pub verdict: String,
}

/// Supported shape forms whose scheme or surface cue is named by the query;
/// the shape model is a router, never an answer authority.
pub fn route_shape_forms(
    shape_model: &crate::model::ShapeModel,
    query: &str,
) -> Vec<String> {
    let lower = query.to_ascii_lowercase();
    let support = shape_model.support_by_scheme();
    let mut schemes: Vec<String> = support
        .into_iter()
        .filter(|(_, row)| row.get("supported_shapes").copied().unwrap_or(0) > 0)
        .map(|(scheme, _)| scheme)
        .collect();
    schemes.sort();
    const WEAK_CUES: &[&str] = &[
        "is", "are", "was", "were", "be", "the", "a", "an", "of", "and", "or",
        "if", "when", "then", "means", "=", "?", ":", "fn", "func", "def",
        "function", "rule", "law", "claim",
    ];
    schemes
        .into_iter()
        .filter(|scheme| {
            let phrase = scheme.replace('_', " ");
            if contains_phrase(&lower, &phrase) {
                return true;
            }
            let cues = crate::shape_schema::surface_cues(scheme);
            cues.iter().any(|(_, cue)| {
                let trimmed = cue.trim().to_ascii_lowercase();
                trimmed.len() >= 4
                    && !WEAK_CUES.contains(&trimmed.as_str())
                    && contains_phrase(&lower, &trimmed)
            })
        })
        .collect()
}

/// Measure each shape form against projected findings: a form with findings
/// is `useful`; supported shapes without findings stay `router_only`; a form
/// with no supported shape witness is `witness_only` and ranks last.
pub fn form_efficacy(
    shape_model: &crate::model::ShapeModel,
    model: &DomainModel,
) -> Vec<FormEfficacy> {
    let findings = model.findings();
    let support = shape_model.support_by_scheme();
    let mut out: Vec<FormEfficacy> = support
        .into_iter()
        .map(|(scheme, row)| {
            let shapes = row.get("shapes").copied().unwrap_or(0);
            let supported_shapes = row.get("supported_shapes").copied().unwrap_or(0);
            let surface_cues = crate::form::shape_cues(shape_model, &scheme).len();
            let matching: Vec<&Finding> = findings
                .iter()
                .filter(|finding| finding.form == scheme)
                .collect();
            let finding_support: usize = matching.iter().map(|finding| finding.support).sum();
            let verdict = if supported_shapes == 0 {
                "witness_only"
            } else if !matching.is_empty() {
                "useful"
            } else {
                "router_only"
            };
            FormEfficacy {
                scheme,
                shapes,
                supported_shapes,
                surface_cues,
                findings: matching.len(),
                finding_support,
                verdict: verdict.to_string(),
            }
        })
        .collect();
    out.sort_by(|left, right| {
        let rank = |verdict: &str| match verdict {
            "useful" => 0,
            "router_only" => 1,
            _ => 2,
        };
        rank(&left.verdict)
            .cmp(&rank(&right.verdict))
            .then_with(|| right.finding_support.cmp(&left.finding_support))
            .then_with(|| right.findings.cmp(&left.findings))
            .then_with(|| left.scheme.cmp(&right.scheme))
    });
    out
}

/// Shape-guided span discovery when no canonical finding key exists: select a
/// supported form whose scheme/cue is named by the question, then collect exact
/// library line witnesses containing that cue.
pub fn discover_shape_finding(
    shape_model: &crate::model::ShapeModel,
    query: &str,
    documents: &[LibraryDocument],
) -> Option<Finding> {
    let scheme = route_shape_forms(shape_model, query).into_iter().next()?;
    let cues: Vec<String> = crate::shape_schema::surface_cues(&scheme)
        .iter()
        .map(|(_, cue)| cue.trim().to_string())
        .filter(|cue| !cue.is_empty())
        .collect();
    let mut spans = BTreeSet::new();
    for document in documents {
        for (index, line) in document.text.lines().enumerate() {
            let named_scheme = contains_phrase(line, &scheme.replace('_', " "));
            let cue_match = cues.iter().any(|cue| contains_phrase(line, cue));
            if named_scheme || cue_match {
                spans.insert(ClaimSpan {
                    source: document.source.clone(),
                    source_hash: document.source_hash.clone(),
                    locator: format!("line:{}", index + 1),
                    domain_id: "library".to_string(),
                });
                break;
            }
        }
    }
    if spans.is_empty() {
        return None;
    }
    let spans: Vec<ClaimSpan> = spans.into_iter().take(MAX_FINDING_SPANS).collect();
    let sources: Vec<String> = spans
        .iter()
        .map(|span| span.source.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    Some(Finding::new(
        &scheme,
        &normalize_question(query),
        "shape_candidate",
        "candidate",
        crate::domain::DOMAIN_TIER_INFERRED,
        sources.len(),
        sources,
        Vec::new(),
        Vec::new(),
        spans,
        Vec::new(),
    ))
}

/// Project code contracts/bodies into the same finding shape as prose claims:
/// line spans, Observed/Inferred tier, and content-addressed id.
pub fn code_findings(file: &std::path::Path, text: &str) -> Vec<Finding> {
    let Some(adapter) = rheo_code::code_reader::adapter_for(file) else {
        return Vec::new();
    };
    let Some(language) = adapter.language else {
        return Vec::new();
    };
    let source = file.display().to_string();
    let source_hash = short_digest(text);
    let mut out = Vec::new();
    for name in rheo_code::code_reader::function_names(language, text) {
        let Some((start, end)) =
            rheo_code::code_reader::function_line_range(language, text, &name)
        else {
            continue;
        };
        let explained = rheo_code::code_reader::explain(language, text, &name).is_ok();
        let span = ClaimSpan {
            source: source.clone(),
            source_hash: source_hash.clone(),
            locator: format!("line:{start}-{end}"),
            domain_id: "code".to_string(),
        };
        let key = format!("{source}:{name}");
        out.push(Finding::new(
            "operation",
            &key,
            "function_contract",
            if explained { "admitted" } else { "refused" },
            plugin_api::Tier::Observed.title(),
            1,
            vec![source.clone()],
            Vec::new(),
            vec![name.clone()],
            vec![span],
            Vec::new(),
        ));
        if rheo_code::code_reader::documented_contract(language, text, &name).is_some() {
            out.push(Finding::new(
                "claim",
                &format!("{source}:{name}:contract"),
                "documented_contract",
                if explained { "admitted" } else { "refused" },
                plugin_api::Tier::Observed.title(),
                1,
                vec![source.clone()],
                Vec::new(),
                vec![name],
                vec![ClaimSpan {
                    source: source.clone(),
                    source_hash: source_hash.clone(),
                    locator: format!("line:{start}-{end}"),
                    domain_id: "code".to_string(),
                }],
                Vec::new(),
            ));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Pareto gate for new shape forms: keep a form only when projected findings
/// make it useful; router-only stays as a prior, witness-only is demoted.
pub fn form_passes_pareto(efficacy: &FormEfficacy) -> bool {
    efficacy.verdict == "useful"
}

impl DomainModel {
    /// Project active canonical terms and claim/rule/equation fingerprints into
    /// one content-addressed finding view with exact ledger spans.
    pub fn findings(&self) -> Vec<Finding> {
        build_findings(self)
    }

    /// Resolve a question to ranked findings using canonical phrases and
    /// aliases; an empty result is a named absence, never a guess.
    pub fn lookup_findings(&self, query: &str) -> Vec<Finding> {
        lookup_findings(self, query)
    }

    pub fn form_efficacy(
        &self,
        shape_model: &crate::model::ShapeModel,
    ) -> Vec<FormEfficacy> {
        form_efficacy(shape_model, self)
    }



}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn library_spans_attach_once_per_document_and_shape_discovery_uses_supported_forms() {
        let mut finding = Finding::new(
            "term",
            "clifford algebra",
            "algebra",
            "admitted",
            "Inferred",
            1,
            vec!["book:a".to_string()],
            vec!["domain:a".to_string()],
            vec!["clifford".to_string()],
            vec![ClaimSpan {
                source: "book:a".to_string(),
                source_hash: "hash-a".to_string(),
                locator: "line:1".to_string(),
                domain_id: "domain:a".to_string(),
            }],
            Vec::new(),
        );
        let documents = vec![
            LibraryDocument {
                source: "library:one".to_string(),
                source_hash: "hash-one".to_string(),
                text: "Intro\nThe Clifford algebra describes geometry.\nAnother Clifford algebra line.\n".to_string(),
            },
            LibraryDocument {
                source: "library:two".to_string(),
                source_hash: "hash-two".to_string(),
                text: "No mention here.\n".to_string(),
            },
        ];
        assert_eq!(attach_library_spans(std::slice::from_mut(&mut finding), &documents), 1);
        assert_eq!(finding.spans.len(), 2);
        assert_eq!(finding.support, 2);
        assert!(finding
            .spans
            .iter()
            .any(|span| span.source == "library:one" && span.locator == "line:2"));

        use crate::model::{ShapeModel, ShapeProvenance, ShapeRecord};
        let mut shape_model = ShapeModel::empty();
        let mut shape = ShapeRecord::new(
            "conditional",
            BTreeMap::new(),
            json!({"relation": "conditional"}),
            vec![
                ShapeProvenance {
                    source: "doc:one".to_string(),
                    source_hash: "h1".to_string(),
                    kind: "doc".to_string(),
                    locator: "line:1".to_string(),
                },
                ShapeProvenance {
                    source: "doc:two".to_string(),
                    source_hash: "h2".to_string(),
                    kind: "doc".to_string(),
                    locator: "line:2".to_string(),
                },
            ],
        );
        shape.id = shape.compute_id();
        shape_model.upsert(shape);
        shape_model.normalize();
        shape_model.model_id = shape_model.compute_id();
        let discovered = discover_shape_finding(
            &shape_model,
            "show me a conditional: if the sky is dark then it rains",
            &[LibraryDocument {
                source: "library:logic".to_string(),
                source_hash: "h-logic".to_string(),
                text: "If the sky is dark, then the ground is wet.\n".to_string(),
            }],
        )
        .expect("shape-discovered finding");
        assert_eq!(discovered.form, "conditional");
        assert_eq!(discovered.status, "candidate");
        assert!(!discovered.spans.is_empty());
        assert!(discover_shape_finding(
            &shape_model,
            "what is a missingtermxyz?",
            &[LibraryDocument {
                source: "library:logic".to_string(),
                source_hash: "h-logic".to_string(),
                text: "A missingtermxyz is a word in a sentence.\n".to_string(),
            }],
        )
        .is_none());

        let code = code_findings(
            std::path::Path::new("sample.py"),
            "def add(left, right):\n    return left + right\n",
        );
        assert!(!code.is_empty());
        let operation = code
            .iter()
            .find(|finding| finding.form == "operation")
            .expect("operation finding");
        assert_eq!(operation.kind, "function_contract");
        assert_eq!(operation.status, "admitted");
        assert_eq!(operation.tier, "Observed");
        assert_eq!(operation.spans[0].locator, "line:1-2");
        assert_eq!(operation.spans[0].domain_id, "code");
    }
}
