//! Shared turn response shaping shared by surfaces. These helpers turn
//! structured values into readable prose; transport adapters decide only
//! whether JSON was requested.

use crate::Document;
use serde_json::Value;

/// The one typed outcome a surface renders. Routes classify, resolve scopes,
/// and answer here; CLI/MCP/OpenAI render only the text or the JSON receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnStatus {
    Answered,
    Refused,
    Unknown,
}

impl TurnStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Answered => "answered",
            Self::Refused => "refused",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TurnOutcome {
    pub status: TurnStatus,
    pub tier: Option<plugin_api::Tier>,
    pub text: String,
    pub json: Value,
}

impl TurnOutcome {
    pub fn answer(
        tier: Option<plugin_api::Tier>,
        text: String,
        json: Value,
    ) -> Self {
        Self {
            status: TurnStatus::Answered,
            tier,
            text,
            json,
        }
    }

    pub fn refused(tier: Option<plugin_api::Tier>, text: String, json: Value) -> Self {
        Self {
            status: TurnStatus::Refused,
            tier,
            text,
            json,
        }
    }

    /// The surface's only rendering choice: prose or the receipt JSON.
    pub fn render(&self, json: bool) -> String {
        if json {
            self.json.to_string()
        } else {
            self.text.clone()
        }
    }
}

/// The one declared-answer outcome shared by CLI, MCP, and the service.
pub fn soft_declared_outcome(
    assertion: &crate::soft::SoftAssertion,
    agrees: bool,
    turn: usize,
    question: &str,
) -> TurnOutcome {
    let verdict = if agrees { "yes" } else { "no" };
    let text = format!(
        "answer: {verdict} — declared by you (session turn {turn}; soft fact: {})",
        assertion.sentence
    );
    let json = serde_json::json!({
        "status": "answer",
        "answer": agrees,
        "tier": plugin_api::Tier::Declared.title(),
        "turn": turn,
        "soft_fact": assertion.sentence,
        "question": question,
        "rows": [],
    });
    TurnOutcome::answer(Some(plugin_api::Tier::Declared), text, json)
}

/// Canonical text for an answer declared by the user (a soft assertion). The
/// service and CLI render the same sentence; the turn index is provenance.
pub fn soft_declared_text(
    assertion: &crate::soft::SoftAssertion,
    agrees: bool,
    turn: usize,
) -> String {
    soft_declared_outcome(assertion, agrees, turn, "").text
}

/// Canonical JSON for a declared soft answer. `tier` is the shared
/// `ResponseTier` spelling `Declared`; never `Observed`.
pub fn soft_declared_json(
    assertion: &crate::soft::SoftAssertion,
    agrees: bool,
    turn: usize,
    question: &str,
) -> Value {
    soft_declared_outcome(assertion, agrees, turn, question).json
}

pub fn document_report_text(documents: &[Document]) -> String {
    let mut lines = vec!["Uploaded documents are available as resources:".to_string()];
    for document in documents {
        lines.push(format!("- {} ({})", document.name, document.uri));
    }
    lines.push(
        "Use resources/read with one of these URIs; the service does not interpret attached prose without a reader."
            .to_string(),
    );
    lines.join("\n")
}

pub fn flatten_direct(prefix: &str, value: &Value, lines: &mut Vec<String>) {
    match value {
        Value::String(text) if !text.is_empty() => {
            if prefix.is_empty() {
                lines.push(text.clone());
            } else {
                lines.push(format!("{prefix}: {text}"));
            }
        }
        Value::String(_) => {}
        Value::Number(number) => lines.push(format!("{prefix}: {number}")),
        Value::Bool(flag) => lines.push(format!("{prefix}: {flag}")),
        Value::Array(items) => {
            if items
                .iter()
                .all(|item| !item.is_object() && !item.is_array())
            {
                let parts: Vec<String> = items
                    .iter()
                    .filter_map(|item| match item {
                        Value::String(text) => Some(text.clone()),
                        Value::Null => None,
                        other => Some(other.to_string()),
                    })
                    .collect();
                if !parts.is_empty() {
                    lines.push(format!("{prefix}: {}", parts.join(", ")));
                }
            } else {
                for item in items {
                    flatten_direct(prefix, item, lines);
                }
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                let next = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten_direct(&next, item, lines);
            }
        }
        Value::Null => {}
    }
}

pub fn direct_value_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Object(map) => {
            if map.get("status").and_then(Value::as_str) == Some("resources")
                && let Some(documents) = map.get("documents").and_then(Value::as_array)
            {
                let lines: Vec<String> = documents
                    .iter()
                    .filter_map(|document| {
                        let name = document.get("name").and_then(Value::as_str)?;
                        let uri = document.get("uri").and_then(Value::as_str).unwrap_or("");
                        Some(format!("- {name} ({uri})"))
                    })
                    .collect();
                if !lines.is_empty() {
                    return format!(
                        "Uploaded documents are available as resources:\n{}\nUse resources/read with one of these URIs.",
                        lines.join("\n")
                    );
                }
            }
            if let Some(query) = map.get("query").and_then(Value::as_str) {
                let status = map
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("answer");
                let mut line = format!("{query}: {status}");
                if let Some(tier) = map.get("tier").and_then(Value::as_str) {
                    line.push_str(&format!(" ({tier})"));
                }
                if let Some(missing) = map.get("missing").and_then(Value::as_str) {
                    line.push_str(&format!("; missing {missing}"));
                }
                for proof in ["proof", "positive_proof", "negative_proof"] {
                    if let Some(proof) = map.get(proof).and_then(Value::as_str) {
                        line.push('\n');
                        line.push_str(proof);
                    }
                }
                return line;
            }
            let mut lines = Vec::new();
            if let Some(rows) = map.get("rows").and_then(Value::as_array) {
                for row in rows {
                    let detail = row.get("detail").and_then(Value::as_str).unwrap_or("");
                    if detail.is_empty() {
                        continue;
                    }
                    let label = row.get("label").and_then(Value::as_str).unwrap_or("");
                    if label.is_empty() {
                        lines.push(detail.to_string());
                    } else {
                        lines.push(format!("{label}: {detail}"));
                    }
                }
            }
            if lines.is_empty()
                && let Some(answer) = map.get("answer").and_then(Value::as_str)
            {
                lines.push(answer.to_string());
            }
            if let Some(source) = map.get("source").and_then(Value::as_object) {
                let kind = source
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("source");
                let mut line = format!("source: {kind}");
                for key in ["tool", "entry", "target", "uri"] {
                    if let Some(value) = source.get(key).and_then(Value::as_str)
                        && !value.is_empty()
                    {
                        line.push(' ');
                        line.push_str(value);
                    }
                }
                lines.push(line);
            }
            if let Some(status) = map.get("status").and_then(Value::as_str) {
                lines.insert(0, format!("status: {status}"));
            }
            if let Some(code) = map.get("reason_code").and_then(Value::as_str)
                && !code.is_empty()
            {
                lines.push(format!("reason_code: {code}"));
            }
            if let Some(reason) = map.get("reason").and_then(Value::as_str)
                && !reason.is_empty()
            {
                lines.push(format!("reason: {reason}"));
            }
            for (key, item) in map {
                if matches!(
                    key.as_str(),
                    "rows"
                        | "answer"
                        | "source"
                        | "status"
                        | "reason"
                        | "reason_code"
                        | "next"
                        | "query"
                        | "documents"
                ) {
                    continue;
                }
                flatten_direct(key, item, &mut lines);
            }
            if let Some(next) = map.get("next").and_then(Value::as_array) {
                let steps: Vec<&str> = next.iter().filter_map(Value::as_str).collect();
                if !steps.is_empty() {
                    lines.push(format!("next: {}", steps.join("; ")));
                }
            }
            if lines.is_empty() {
                "no answer".to_string()
            } else {
                lines.join("\n")
            }
        }
        Value::Array(items) => items
            .iter()
            .map(direct_value_text)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_outcome_renders_one_text_and_one_receipt() {
        let assertion = crate::soft::SoftAssertion {
            subject: "Germany".to_string(),
            predicate: "fun place".to_string(),
            polarity: "positive".to_string(),
            sentence: "Germany is a fun place.".to_string(),
            turn: 2,
        };
        let outcome = soft_declared_outcome(&assertion, true, 2, "Is Germany a fun place?");
        assert_eq!(outcome.status, TurnStatus::Answered);
        assert_eq!(outcome.tier, Some(plugin_api::Tier::Declared));
        assert!(outcome.render(false).contains("declared by you"));
        let receipt: Value = serde_json::from_str(&outcome.render(true)).expect("json");
        assert_eq!(receipt["tier"], "Declared");
        assert_eq!(receipt["answer"], true);
        assert_eq!(receipt["turn"], 2);
    }
}

