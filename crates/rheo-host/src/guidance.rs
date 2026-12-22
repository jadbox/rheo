//! Commander-Data-style grounded guidance: optional observations and
//! falsifiable follow-up questions attached to an answer envelope. Every
//! string passes the Data-register token gate; insights are inferred/form-key
//! labelled or carry a source span, never cross-session private facts.

use rheo_effect::response::render::check_data_register;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const MAX_INSIGHTS: usize = 2;
pub const MAX_FOLLOW_UPS: usize = 3;
pub const MAX_ASSUMPTIONS: usize = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Guidance {
    pub insights: Vec<String>,
    pub assumptions: Vec<String>,
    pub suggested_follow_ups: Vec<String>,
}

fn push_unique(list: &mut Vec<String>, seen: &mut BTreeSet<String>, text: String, limit: usize) {
    if list.len() >= limit {
        return;
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() || text.len() > 240 {
        return;
    }
    if check_data_register(&text).is_err() {
        return;
    }
    if seen.insert(text.clone()) {
        list.push(text);
    }
}

fn clean_detail(raw: &str) -> String {
    let trimmed = raw.trim().replace(['\n', '\r'], " ");
    if trimmed.chars().count() > 160 {
        format!("{}...", trimmed.chars().take(157).collect::<String>())
    } else {
        trimmed
    }
}

fn gather_findings(value: &Value, out: &mut Vec<String>, depth: usize) {
    if depth > 8 || out.len() >= MAX_INSIGHTS {
        return;
    }
    match value {
        Value::Array(items) => {
            for item in items {
                gather_findings(item, out, depth + 1);
                if out.len() >= MAX_INSIGHTS {
                    break;
                }
            }
        }
        Value::Object(map) => {
            let detail = map
                .get("detail")
                .or_else(|| map.get("message"))
                .or_else(|| map.get("reason"))
                .and_then(Value::as_str);
            let file = map.get("file").and_then(Value::as_str);
            let line = map
                .get("line")
                .or_else(|| map.get("line_start"))
                .and_then(Value::as_u64);
            let source = map.get("source").and_then(Value::as_str);
            if let (Some(detail), Some(file)) = (detail, file) {
                let at = line
                    .map(|line| format!("{file}:{line}"))
                    .unwrap_or_else(|| file.to_string());
                out.push(format!("Observed span {at}: {}.", clean_detail(detail)));
            } else if let (Some(detail), Some(source)) = (detail, source)
                && (source.starts_with("library:")
                    || source.starts_with("public:")
                    || source.contains(':'))
            {
                out.push(format!("Observed span {source}: {}.", clean_detail(detail)));
            }
            for (key, child) in map {
                // Never traverse already-rendered guidance or raw prose bodies
                // to avoid inventing observations from quoted text.
                if matches!(
                    key.as_str(),
                    "insights" | "suggested_follow_ups" | "answer" | "body" | "text" | "quote"
                ) {
                    continue;
                }
                gather_findings(child, out, depth + 1);
                if out.len() >= MAX_INSIGHTS {
                    break;
                }
            }
        }
        _ => {}
    }
}

/// Derive grounded insights and suggested follow-up questions from one result
/// envelope. Uses only the current result; never reads another party's store.
pub fn build(value: &Value, question: Option<&str>) -> Guidance {
    let mut insights = Vec::new();
    let mut assumptions = Vec::new();
    let mut follow_ups = Vec::new();
    let mut insight_seen = BTreeSet::new();
    let mut assumption_seen = BTreeSet::new();
    let mut follow_seen = BTreeSet::new();

    // 1. Tier-labelled active inferred forms from participation receipts.
    let participation = value
        .get("participation")
        .or_else(|| value.get("receipt").and_then(|r| r.get("participation")));
    if let Some(active_keys) = participation
        .and_then(|p| p.get("active_keys"))
        .and_then(Value::as_array)
    {
        for pair in active_keys {
            if insights.len() >= MAX_INSIGHTS {
                break;
            }
            let (id, key) = match pair {
                Value::Array(items) if items.len() >= 2 => (
                    items[0].as_str().unwrap_or_default(),
                    items[1].as_str().unwrap_or_default(),
                ),
                _ => continue,
            };
            if id.is_empty() || key.is_empty() {
                continue;
            }
            push_unique(
                &mut insights,
                &mut insight_seen,
                format!("Inferred form `{id}` ({key}) participated in this result."),
                MAX_INSIGHTS,
            );
        }
    }

    // 2. Observed findings/spans already present in this result.
    if insights.len() < MAX_INSIGHTS {
        let mut findings = Vec::new();
        gather_findings(value, &mut findings, 0);
        for finding in findings {
            push_unique(&mut insights, &mut insight_seen, finding, MAX_INSIGHTS);
        }
    }

    // 3. Latent forms name concrete missing evidence / falsifiers.
    if let Some(latent) = participation
        .and_then(|p| p.get("latent"))
        .and_then(Value::as_array)
    {
        for item in latent {
            if follow_ups.len() >= MAX_FOLLOW_UPS {
                break;
            }
            let id = item.get("id").and_then(Value::as_str).unwrap_or_default();
            if id.is_empty() {
                continue;
            }
            let cause = item
                .get("cause")
                .and_then(Value::as_str)
                .unwrap_or("missing evidence");
            push_unique(
                &mut follow_ups,
                &mut follow_seen,
                format!(
                    "What attested evidence would satisfy latent form `{id}` ({})?",
                    clean_detail(cause)
                ),
                MAX_FOLLOW_UPS,
            );
        }
    }

    // 4. Follow-up hints become concrete remediation questions.
    if let Some(hints) = value
        .get("follow_up")
        .and_then(|f| f.get("hints"))
        .and_then(Value::as_array)
    {
        for hint in hints {
            if follow_ups.len() >= MAX_FOLLOW_UPS {
                break;
            }
            let kind = hint.get("kind").and_then(Value::as_str).unwrap_or("hint");
            let file = hint.get("file").and_then(Value::as_str).unwrap_or_default();
            let line = hint.get("line").and_then(Value::as_u64);
            let target = hint
                .get("target")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let question = if !file.is_empty() {
                let at = line
                    .map(|line| format!("{file}:{line}"))
                    .unwrap_or_else(|| file.to_string());
                format!("How should `{at}` address `{kind}`?")
            } else if !target.is_empty() {
                format!("What resolves the `{kind}` target `{target}`?")
            } else {
                format!("Which source span resolves the `{kind}` hint?")
            };
            push_unique(&mut follow_ups, &mut follow_seen, question, MAX_FOLLOW_UPS);
        }
    }

    // 5. Abductive probes or gaps.
    if follow_ups.len() < MAX_FOLLOW_UPS {
        let probes = value
            .get("abductive_probe")
            .or_else(|| value.get("abductive_probes"))
            .or_else(|| value.get("probes"));
        if let Some(probe) = probes {
            if let Some(question) = probe
                .get("probe_question")
                .and_then(Value::as_str)
                .filter(|q| !q.is_empty())
            {
                push_unique(
                    &mut follow_ups,
                    &mut follow_seen,
                    clean_detail(question),
                    MAX_FOLLOW_UPS,
                );
            } else {
                let probe_text = probe.to_string();
                if probe_text.contains("missing") || probe_text.contains("probe") {
                    push_unique(
                        &mut follow_ups,
                        &mut follow_seen,
                        "Which missing premise would discharge the abductive probe?".to_string(),
                        MAX_FOLLOW_UPS,
                    );
                }
            }
        }
        let gap = value
            .get("reason_code")
            .and_then(Value::as_str)
            .filter(|code| !code.is_empty())
            .or_else(|| {
                value
                    .get("status")
                    .and_then(Value::as_str)
                    .filter(|status| matches!(*status, "unknown" | "refused" | "error"))
            });
        if follow_ups.len() < MAX_FOLLOW_UPS
            && let Some(gap) = gap
        {
            push_unique(
                &mut follow_ups,
                &mut follow_seen,
                format!("Which source or attested claim resolves `{gap}`?"),
                MAX_FOLLOW_UPS,
            );
        }
    }

    // 6. Grounded source/term follow-ups when the result names a source.
    if follow_ups.len() < MAX_FOLLOW_UPS {
        if let Some(source) = value
            .get("source")
            .and_then(Value::as_str)
            .filter(|source| !source.is_empty())
        {
            push_unique(
                &mut follow_ups,
                &mut follow_seen,
                format!(
                    "What contradicts the cited claim in `{}`?",
                    clean_detail(source)
                ),
                MAX_FOLLOW_UPS,
            );
        }
        if let Some(question) = question {
            let normalized = crate::holon_router::NormalizedPrompt::parse(question);
            let topic = normalized
                .canonical
                .trim_end_matches(['?', '.', '!'])
                .split_whitespace()
                .filter(|word| word.len() >= 4)
                .take(5)
                .collect::<Vec<_>>()
                .join(" ");
            if !topic.is_empty() && follow_ups.is_empty() {
                push_unique(
                    &mut follow_ups,
                    &mut follow_seen,
                    format!("Which attested span defines or falsifies `{topic}`?"),
                    MAX_FOLLOW_UPS,
                );
            }
        }
    }

    // Tacit assumptions surfaced strictly from declared falsifiers / gaps.
    if let Some(falsifiers) = participation
        .and_then(|p| p.get("falsifiers"))
        .and_then(Value::as_array)
    {
        for item in falsifiers {
            if assumptions.len() >= MAX_ASSUMPTIONS {
                break;
            }
            if let Value::Array(pair) = item
                && pair.len() >= 2
                && let (Some(form), Some(falsifier)) = (pair[0].as_str(), pair[1].as_str())
                && !falsifier.trim().is_empty()
            {
                push_unique(
                    &mut assumptions,
                    &mut assumption_seen,
                    format!(
                        "Form `{form}` assumes no counterexample: {}.",
                        clean_detail(falsifier)
                    ),
                    MAX_ASSUMPTIONS,
                );
            }
        }
    }
    if assumptions.len() < MAX_ASSUMPTIONS
        && let Some(reason_code) = value.get("reason_code").and_then(Value::as_str)
    {
        match reason_code {
            "missing_mechanism" => push_unique(
                &mut assumptions,
                &mut assumption_seen,
                "Answer requires a function or causal clause, not an incidental mention."
                    .to_string(),
                MAX_ASSUMPTIONS,
            ),
            "missing_definition" => push_unique(
                &mut assumptions,
                &mut assumption_seen,
                "Answer requires a definitional clause, not an incidental mention.".to_string(),
                MAX_ASSUMPTIONS,
            ),
            _ => {}
        }
    }

    if follow_ups.len() > MAX_FOLLOW_UPS {
        follow_ups.truncate(MAX_FOLLOW_UPS);
    }
    Guidance {
        insights,
        assumptions,
        suggested_follow_ups: follow_ups,
    }
}

/// Attach optional structured guidance fields to a result JSON object. Existing
/// fields are preserved; empty insights are omitted rather than fabricated.
pub fn attach(value: &mut Value, question: Option<&str>) {
    let Some(object) = value.as_object_mut() else {
        return;
    };
    if object.contains_key("insights") && object.contains_key("suggested_follow_ups") {
        return;
    }
    let guidance = build(&Value::Object(object.clone()), question);
    if !guidance.insights.is_empty() {
        object
            .entry("insights".to_string())
            .or_insert_with(|| json!(guidance.insights));
    } else if !object.contains_key("insights") {
        // Unknown/unspanned results omit insights; status already names Unknown.
        object.insert("insights".to_string(), json!([]));
    }
    if !guidance.assumptions.is_empty() {
        object
            .entry("assumptions".to_string())
            .or_insert_with(|| json!(guidance.assumptions));
    }
    if !guidance.suggested_follow_ups.is_empty() {
        object
            .entry("suggested_follow_ups".to_string())
            .or_insert_with(|| json!(guidance.suggested_follow_ups));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guidance_is_grounded_tier_labelled_and_falsifiable() {
        let value = json!({
            "status": "ok",
            "source": "library:rust_book.pdf",
            "participation": {
                "active_keys": [["claim", "claim:subject_predicate"]],
                "falsifiers": [["claim", "a counterexample contradicting the claim"]],
                "latent": [{
                    "id": "definition_form",
                    "cause": "missing effect(s): define"
                }]
            },
            "follow_up": {
                "hints": [{
                    "kind": "broken_link",
                    "file": "docs/guide.md",
                    "line": 12,
                    "target": "missing.md"
                }]
            }
        });
        let guidance = build(&value, Some("what is a closure in Rust?"));
        assert!(guidance.insights.len() <= MAX_INSIGHTS);
        assert!(
            guidance
                .insights
                .iter()
                .any(|text| text.contains("Inferred form `claim`")),
            "{guidance:?}"
        );
        assert!(
            guidance
                .assumptions
                .iter()
                .any(|text| text.contains("Form `claim` assumes no counterexample")),
            "{guidance:?}"
        );
        assert!(
            guidance.insights.iter().all(|text| {
                check_data_register(text).is_ok()
                    && !text.contains("certainly")
                    && !text.contains("I'm")
            }),
            "{guidance:?}"
        );
        assert!(
            (2..=3).contains(&guidance.suggested_follow_ups.len()),
            "{guidance:?}"
        );
        assert!(
            guidance
                .suggested_follow_ups
                .iter()
                .any(|text| text.contains("latent form `definition_form`")),
            "{guidance:?}"
        );
        assert!(
            guidance
                .suggested_follow_ups
                .iter()
                .any(|text| text.contains("docs/guide.md:12")),
            "{guidance:?}"
        );
    }

    #[test]
    fn guidance_refuses_contractions_and_filler_and_omits_unknown_insights() {
        let mut value = json!({
            "status": "unknown",
            "reason_code": "model_unmatched"
        });
        attach(&mut value, Some("what is a kidney in 3 paragraphs?"));
        assert_eq!(value["insights"], json!([]));
        let follow = value["suggested_follow_ups"].as_array().expect("followups");
        assert_eq!(follow.len(), 1, "{follow:?}");
        for text in follow.iter().filter_map(Value::as_str) {
            assert!(check_data_register(text).is_ok(), "{text}");
            assert!(!text.contains("paragraphs"), "leaked shape suffix: {text}");
            assert!(
                !text.contains("What counterexample would revise this result?"),
                "{text}"
            );
        }
        assert!(check_data_register("I'm certainly happy to help").is_err());
    }
}
