//! Typed conversational state shared by the HTTP service and MCP.
//!
//! A session stores the effective question, its status, the cited rows, the
//! attachment digests in scope, and any unresolved document gap. Follow-ups
//! resolve only through explicit templates or a pending gap; an unresolved
//! reference is a named clarification, never a guessed referent. CLI
//! single-invocation use stays stateless.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentDigest {
    pub name: String,
    pub digest: String,
}

impl AttachmentDigest {
    pub fn from_text(name: &str, text: &str) -> Self {
        Self {
            name: name.to_string(),
            digest: format!("{:016x}", rheo_effect::document_hash(text)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusRow {
    pub label: String,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnStatus {
    Answered,
    Unknown,
    Refused,
    Clarified,
}

impl TurnStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Answered => "answered",
            Self::Unknown => "unknown",
            Self::Refused => "refused",
            Self::Clarified => "clarified",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnScope {
    #[serde(default)]
    pub attachments: Vec<AttachmentDigest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reader: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

impl TurnScope {
    pub fn from_documents<'a>(
        documents: impl IntoIterator<Item = (&'a str, &'a str)>,
        reader: Option<&str>,
    ) -> Self {
        Self {
            attachments: documents
                .into_iter()
                .map(|(name, text)| AttachmentDigest::from_text(name, text))
                .collect(),
            reader: reader.map(str::to_string),
            source: None,
        }
    }

    pub fn with_source(mut self, source: Option<&str>) -> Self {
        self.source = source.map(str::to_string);
        self
    }

    /// A new attachment digest or a changed source means a gap retry is
    /// grounded in different evidence; an unchanged scope is still allowed to
    /// retry (it will honestly report the same gap again).
    pub fn changed_since(&self, previous: &TurnScope) -> bool {
        self.reader != previous.reader
            || self.source != previous.source
            || self.attachments != previous.attachments
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnState {
    pub effective_question: String,
    pub status: TurnStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_code: Option<String>,
    #[serde(default)]
    pub scope: TurnScope,
    #[serde(default)]
    pub clauses: Vec<FocusRow>,
    #[serde(default)]
    pub candidates: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_gap: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationState {
    pub session: String,
    pub turns: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<TurnState>,
}

impl ConversationState {
    pub fn new(session: &str) -> Self {
        Self {
            session: session.to_string(),
            turns: 0,
            current: None,
        }
    }

    pub fn record(
        &mut self,
        question: &str,
        observation: TurnObservation,
        scope: TurnScope,
    ) -> TurnState {
        self.turns += 1;
        let pending_gap = if observation.status == TurnStatus::Unknown {
            Some(question.to_string())
        } else {
            None
        };
        let state = TurnState {
            effective_question: question.to_string(),
            status: observation.status,
            reason_code: observation.reason_code,
            scope,
            clauses: observation.rows,
            candidates: observation.candidates,
            pending_gap,
        };
        self.current = Some(state.clone());
        state
    }

    pub fn pending_gap(&self) -> Option<&str> {
        self.current
            .as_ref()
            .and_then(|state| state.pending_gap.as_deref())
    }
}

/// What one answer surface observed, parsed from its JSON or text rendering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnObservation {
    pub status: TurnStatus,
    pub reason_code: Option<String>,
    pub rows: Vec<FocusRow>,
    pub candidates: Vec<String>,
}

impl Default for TurnObservation {
    fn default() -> Self {
        Self {
            status: TurnStatus::Answered,
            reason_code: None,
            rows: Vec::new(),
            candidates: Vec::new(),
        }
    }
}

impl TurnObservation {
    pub fn from_output(stdout: &str) -> Self {
        let trimmed = stdout.trim();
        if trimmed.starts_with('{')
            && let Ok(value) = serde_json::from_str::<Value>(trimmed)
        {
            return Self::from_json(&value);
        }
        Self::from_text(stdout)
    }

    pub fn from_text(text: &str) -> Self {
        let trimmed = text.trim_start();
        let lower = trimmed.to_ascii_lowercase();
        let status = if lower.starts_with("refused:")
            || lower.starts_with("status: refused")
            || lower.starts_with("refused ")
        {
            TurnStatus::Refused
        } else if lower.starts_with("unknown:")
            || lower.starts_with("status: unknown")
            || lower.contains("\nstatus: unknown")
            || lower.starts_with("clarify:")
            || lower.starts_with("status: clarify")
        {
            if lower.starts_with("clarify:") || lower.starts_with("status: clarify") {
                TurnStatus::Clarified
            } else {
                TurnStatus::Unknown
            }
        } else {
            TurnStatus::Answered
        };
        let reason_code = if status == TurnStatus::Unknown {
            Some("unknown".to_string())
        } else if status == TurnStatus::Refused {
            Some("refused".to_string())
        } else {
            None
        };
        let candidates = extract_candidates(text);
        let mut rows = Vec::new();
        for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
            if rows.len() >= 8 {
                break;
            }
            if line.starts_with("hint:") || line.starts_with("note:") || line.starts_with("next:") {
                continue;
            }
            let (label, detail) = match line.split_once(':') {
                Some((label, rest)) if label.len() <= 32 && !label.contains(' ') => {
                    (label.trim().to_string(), rest.trim().to_string())
                }
                _ => ("answer".to_string(), line.to_string()),
            };
            if detail.is_empty() {
                continue;
            }
            rows.push(FocusRow {
                label,
                detail: truncate(&detail, 500),
                page: None,
                proof: None,
            });
        }
        Self {
            status,
            reason_code,
            rows,
            candidates,
        }
    }

    pub fn from_json(value: &Value) -> Self {
        if let Some(text) = value.as_str() {
            return Self::from_text(text);
        }
        let status_text = value
            .get("status")
            .and_then(Value::as_str)
            .or_else(|| value.get("outcome").and_then(Value::as_str))
            .unwrap_or("");
        let reason_code = value
            .get("reason_code")
            .and_then(Value::as_str)
            .filter(|code| !code.is_empty())
            .map(str::to_string);
        let answer_text = value.get("answer").and_then(Value::as_str).unwrap_or("");
        let clarify = value
            .get("clarify")
            .and_then(Value::as_str)
            .is_some_and(|text| !text.is_empty());
        let unknown = status_text.eq_ignore_ascii_case("unknown")
            || reason_code
                .as_deref()
                .is_some_and(|code| code.contains("unknown") || code.starts_with("no_attested"))
            || answer_text.trim_start().starts_with("unknown:");
        let refused = status_text.eq_ignore_ascii_case("refused")
            || answer_text.trim_start().starts_with("refused:");
        let status = if clarify || status_text.eq_ignore_ascii_case("clarify") {
            TurnStatus::Clarified
        } else if unknown {
            TurnStatus::Unknown
        } else if refused {
            TurnStatus::Refused
        } else {
            TurnStatus::Answered
        };
        let mut rows = Vec::new();
        if let Some(items) = value.get("rows").and_then(Value::as_array) {
            for item in items.iter().take(8) {
                let label = item
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or("answer")
                    .to_string();
                let detail = item
                    .get("detail")
                    .and_then(Value::as_str)
                    .or_else(|| item.get("answer").and_then(Value::as_str))
                    .or_else(|| item.get("text").and_then(Value::as_str))
                    .map(str::to_string)
                    .unwrap_or_else(|| item.to_string());
                if detail.trim().is_empty() {
                    continue;
                }
                rows.push(FocusRow {
                    label,
                    detail: truncate(&detail, 500),
                    page: item
                        .get("page")
                        .and_then(Value::as_u64)
                        .or_else(|| item.get("line").and_then(Value::as_u64)),
                    proof: item
                        .get("proof")
                        .or_else(|| item.get("id"))
                        .and_then(Value::as_str)
                        .map(str::to_string),
                });
            }
        } else if !answer_text.is_empty() {
            rows.push(FocusRow {
                label: "answer".to_string(),
                detail: truncate(answer_text, 500),
                page: None,
                proof: None,
            });
        }
        let mut candidates: Vec<String> = value
            .get("candidates")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        if candidates.is_empty() {
            let joined = std::iter::once(value.get("reason").and_then(Value::as_str).unwrap_or(""))
                .chain(rows.iter().map(|row| row.detail.as_str()))
                .collect::<Vec<_>>()
                .join("\n");
            candidates = extract_candidates(&joined);
        }
        Self {
            status,
            reason_code,
            rows,
            candidates,
        }
    }
}

pub(crate) fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max).collect();
    out.push('…');
    out
}

/// Candidates named by an order refusal (`known forms include: a, b, c`).
fn extract_candidates(text: &str) -> Vec<String> {
    let Some(index) = text.find("known forms include:") else {
        return Vec::new();
    };
    let tail = &text[index + "known forms include:".len()..];
    let line = tail.lines().next().unwrap_or(tail).trim();
    line.trim_end_matches(['.', '!', '?'])
        .split(',')
        .map(|item| item.trim().trim_matches('`').to_string())
        .filter(|item| !item.is_empty() && item.len() <= 48)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowupMode {
    TopicSubstitution,
    GapRetry,
    Repeat,
}

impl FollowupMode {
    pub fn id(self) -> &'static str {
        match self {
            Self::TopicSubstitution => "topic_substitution",
            Self::GapRetry => "gap_retry",
            Self::Repeat => "repeat",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FollowupResolution {
    Independent,
    Rewritten {
        question: String,
        mode: FollowupMode,
        source_question: Option<String>,
        new_document: bool,
    },
    Clarify {
        reason: String,
    },
}

/// Resolve one referential follow-up against the session's typed focus.
///
/// The rewrite is syntactic and bounded: a question template plus a new
/// topic, a pending gap retry, or a repeat. Anything referential that does not
/// match one template is `Clarify`, never a guessed referent.
pub fn resolve_followup(
    state: Option<&ConversationState>,
    followup: &str,
    scope: &TurnScope,
) -> FollowupResolution {
    let raw = followup.trim();
    let lower = raw.to_ascii_lowercase();
    let cleaned = lower.trim_end_matches(['.', '!', '?']).trim().to_string();
    if cleaned.is_empty() {
        return FollowupResolution::Independent;
    }
    if is_gap_retry(&cleaned) {
        return match state.and_then(|state| state.current.as_ref()) {
            Some(previous) if previous.pending_gap.is_some() => {
                let question = previous.pending_gap.clone().unwrap_or_default();
                let new_document = scope.changed_since(&previous.scope);
                FollowupResolution::Rewritten {
                    question: question.clone(),
                    mode: FollowupMode::GapRetry,
                    source_question: Some(question),
                    new_document,
                }
            }
            Some(_) => FollowupResolution::Clarify {
                reason: "no pending unanswered question to retry; ask the question directly"
                    .to_string(),
            },
            None => FollowupResolution::Clarify {
                reason: "no prior turn is in scope to retry; ask the question directly".to_string(),
            },
        };
    }
    if is_repeat(&cleaned) {
        return match state.and_then(|state| state.current.as_ref()) {
            Some(previous) => FollowupResolution::Rewritten {
                question: previous.effective_question.clone(),
                mode: FollowupMode::Repeat,
                source_question: Some(previous.effective_question.clone()),
                new_document: false,
            },
            None => FollowupResolution::Clarify {
                reason: "no previous question is in scope to repeat".to_string(),
            },
        };
    }
    if let Some(topic) = substitution_topic(&cleaned) {
        if is_reference_pronoun(&topic) {
            return FollowupResolution::Clarify {
                reason: format!("unresolved reference `{topic}`; name the subject explicitly"),
            };
        }
        let Some(previous) = state.and_then(|state| state.current.as_ref()) else {
            return FollowupResolution::Clarify {
                reason: "a follow-up needs a previous question in the same session; ask a self-contained question".to_string(),
            };
        };
        return match substitute_topic(&previous.effective_question, &topic) {
            Some(question) => FollowupResolution::Rewritten {
                question,
                mode: FollowupMode::TopicSubstitution,
                source_question: Some(previous.effective_question.clone()),
                new_document: false,
            },
            None => FollowupResolution::Clarify {
                reason: format!(
                    "cannot substitute `{topic}` into the previous question template; ask the full question"
                ),
            },
        };
    }
    if starts_with_pronoun(&cleaned) {
        return FollowupResolution::Clarify {
            reason: format!("unresolved reference in `{raw}`; name the subject explicitly"),
        };
    }
    FollowupResolution::Independent
}

fn is_gap_retry(cleaned: &str) -> bool {
    matches!(
        cleaned,
        "try again"
            | "ask again"
            | "answer again"
            | "answer it"
            | "answer it now"
            | "now answer it"
            | "answer the previous question"
            | "answer the question again"
            | "use this document"
            | "use the document"
            | "with this document"
            | "with the attached document"
            | "now answer"
            | "retry"
    ) || cleaned.starts_with("try again ")
        || cleaned.starts_with("now answer")
        || cleaned.starts_with("use this document")
        || cleaned.starts_with("use the attached document")
        || cleaned.starts_with("with the attached document")
}

fn is_repeat(cleaned: &str) -> bool {
    matches!(
        cleaned,
        "repeat"
            | "repeat that"
            | "repeat the answer"
            | "say that again"
            | "what did you say"
            | "same question"
    )
}

fn substitution_topic(cleaned: &str) -> Option<String> {
    let mut tail = cleaned;
    for cue in [
        "and what about ",
        "and how about ",
        "what about ",
        "how about ",
        "what of ",
    ] {
        if let Some(rest) = tail.strip_prefix(cue) {
            tail = rest.trim();
            return (!tail.is_empty()).then(|| tail.to_string());
        }
    }
    for cue in ["no, i meant ", "no i meant ", "i meant ", "rather "] {
        if let Some(rest) = tail.strip_prefix(cue) {
            tail = rest.trim();
            return (!tail.is_empty()).then(|| tail.to_string());
        }
    }
    if let Some(rest) = tail.strip_prefix("and ") {
        let rest = rest.trim();
        if !rest.is_empty()
            && !rest.split_whitespace().next().is_some_and(|word| {
                matches!(
                    word,
                    "what"
                        | "who"
                        | "how"
                        | "why"
                        | "when"
                        | "where"
                        | "does"
                        | "do"
                        | "is"
                        | "are"
                        | "can"
                        | "should"
                        | "could"
                        | "would"
                )
            })
        {
            return Some(rest.to_string());
        }
    }
    None
}

fn is_reference_pronoun(topic: &str) -> bool {
    let topic = topic
        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != ' ')
        .trim()
        .to_ascii_lowercase();
    matches!(
        topic.as_str(),
        "it" | "that"
            | "this"
            | "them"
            | "those"
            | "one"
            | "the one"
            | "the first one"
            | "the second one"
            | "the last one"
            | "the other one"
            | "the other"
            | "same"
            | "the same"
    ) || topic.starts_with("it ")
        || topic.starts_with("that ")
        || topic.starts_with("this ")
        || topic.starts_with("the first one")
        || topic.starts_with("the second one")
        || topic.starts_with("the other one")
}

fn starts_with_pronoun(cleaned: &str) -> bool {
    [
        "it ",
        "that ",
        "this ",
        "they ",
        "the first one",
        "the second one",
        "the third one",
        "the last one",
        "the other one",
        "the other ",
        "one of them",
        "what about it",
        "how about it",
    ]
    .iter()
    .any(|prefix| cleaned == prefix.trim() || cleaned.starts_with(prefix))
}

const QUESTION_TEMPLATES: &[&str] = &[
    "what is ",
    "what are ",
    "what was ",
    "what were ",
    "who is ",
    "who was ",
    "who were ",
    "define ",
    "describe ",
    "explain ",
    "where is ",
    "when was ",
    "how many ",
];

fn substitute_topic(previous: &str, topic: &str) -> Option<String> {
    let trimmed = previous.trim().trim_end_matches(['?', '.', '!']).trim();
    let lower = trimmed.to_ascii_lowercase();
    for template in QUESTION_TEMPLATES {
        if lower.starts_with(template) {
            let prefix = &trimmed[..template.len() - 1];
            let body = trimmed[template.len()..].trim();
            let topic = normalize_topic(topic, body);
            return Some(format!("{} {topic}?", prefix.trim_end()));
        }
    }
    None
}

fn normalize_topic(topic: &str, previous_body: &str) -> String {
    let topic = topic.trim().trim_end_matches(['?', '.', '!']).trim();
    let lower = topic.to_ascii_lowercase();
    let has_article = [
        "the ", "a ", "an ", "my ", "your ", "its ", "his ", "her ", "their ",
    ]
    .iter()
    .any(|article| lower.starts_with(article));
    let previous_article = ["the ", "a ", "an "]
        .iter()
        .find(|article| previous_body.to_ascii_lowercase().starts_with(*article));
    if !has_article && let Some(article) = previous_article {
        return format!("{}{}", article, topic);
    }
    topic.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(name: &str, text: &str) -> TurnScope {
        TurnScope::from_documents([(name, text)], None)
    }

    fn state_with(question: &str, status: TurnStatus, scope: TurnScope) -> ConversationState {
        let mut state = ConversationState::new("s1");
        state.record(
            question,
            TurnObservation {
                status,
                reason_code: None,
                rows: Vec::new(),
                candidates: Vec::new(),
            },
            scope,
        );
        state
    }

    #[test]
    fn a_topic_followup_substitutes_into_the_previous_question_template() {
        let state = state_with(
            "what is the liver?",
            TurnStatus::Answered,
            scope("a.md", "liver"),
        );
        let next_scope = scope("a.md", "liver");
        assert_eq!(
            resolve_followup(Some(&state), "what about the kidney?", &next_scope),
            FollowupResolution::Rewritten {
                question: "what is the kidney?".to_string(),
                mode: FollowupMode::TopicSubstitution,
                source_question: Some("what is the liver?".to_string()),
                new_document: false,
            }
        );
        assert_eq!(
            resolve_followup(Some(&state), "and the brain?", &next_scope),
            FollowupResolution::Rewritten {
                question: "what is the brain?".to_string(),
                mode: FollowupMode::TopicSubstitution,
                source_question: Some("what is the liver?".to_string()),
                new_document: false,
            }
        );
        assert!(matches!(
            resolve_followup(Some(&state), "what about it?", &next_scope),
            FollowupResolution::Clarify { .. }
        ));
        assert!(matches!(
            resolve_followup(Some(&state), "the second one", &next_scope),
            FollowupResolution::Clarify { .. }
        ));
    }

    #[test]
    fn a_gap_retry_reuses_the_pending_question_and_tracks_new_documents() {
        let mut state = state_with(
            "what is the spleen?",
            TurnStatus::Unknown,
            scope("old.md", "liver"),
        );
        assert_eq!(state.pending_gap(), Some("what is the spleen?"));
        let same = scope("old.md", "liver");
        assert_eq!(
            resolve_followup(Some(&state), "try again", &same),
            FollowupResolution::Rewritten {
                question: "what is the spleen?".to_string(),
                mode: FollowupMode::GapRetry,
                source_question: Some("what is the spleen?".to_string()),
                new_document: false,
            }
        );
        let new = scope("spleen.md", "The spleen filters blood.");
        assert_eq!(
            resolve_followup(Some(&state), "now answer it", &new),
            FollowupResolution::Rewritten {
                question: "what is the spleen?".to_string(),
                mode: FollowupMode::GapRetry,
                source_question: Some("what is the spleen?".to_string()),
                new_document: true,
            }
        );
        state.record(
            "what is the spleen?",
            TurnObservation::from_text("answer: the spleen filters blood"),
            new,
        );
        assert_eq!(state.pending_gap(), None);
        assert!(matches!(
            resolve_followup(Some(&state), "try again", &same),
            FollowupResolution::Clarify { .. }
        ));
    }

    #[test]
    fn repeat_and_missing_state_never_invent_a_referent() {
        let state = state_with(
            "what is the liver?",
            TurnStatus::Answered,
            TurnScope::default(),
        );
        assert_eq!(
            resolve_followup(Some(&state), "repeat that", &TurnScope::default()),
            FollowupResolution::Rewritten {
                question: "what is the liver?".to_string(),
                mode: FollowupMode::Repeat,
                source_question: Some("what is the liver?".to_string()),
                new_document: false,
            }
        );
        assert!(matches!(
            resolve_followup(None, "what about the kidney?", &TurnScope::default()),
            FollowupResolution::Clarify { .. }
        ));
        assert_eq!(
            resolve_followup(Some(&state), "What is the pancreas?", &TurnScope::default()),
            FollowupResolution::Independent
        );
    }

    #[test]
    fn observations_parse_unknown_candidates_and_json_rows() {
        let unknown = TurnObservation::from_text(
            "unknown: no answer\nknown forms include: maze, collect, chase",
        );
        assert_eq!(unknown.status, TurnStatus::Unknown);
        assert_eq!(unknown.candidates, vec!["maze", "collect", "chase"]);
        let json = TurnObservation::from_json(&serde_json::json!({
            "status": "unknown",
            "reason_code": "no_attested_answer",
            "reason": "missing",
            "rows": [{"label": "answer", "detail": "unknown: missing", "page": 3}]
        }));
        assert_eq!(json.status, TurnStatus::Unknown);
        assert_eq!(json.rows[0].page, Some(3));
        let refusal = TurnObservation::from_text("refused: malformed");
        assert_eq!(refusal.status, TurnStatus::Refused);
    }

    #[test]
    fn state_round_trips_as_typed_json() {
        let mut state = state_with(
            "what is the liver?",
            TurnStatus::Answered,
            scope("a.md", "liver"),
        );
        state.record(
            "what is the kidney?",
            TurnObservation::from_text("unknown: no passage"),
            scope("a.md", "liver"),
        );
        let text = serde_json::to_string(&state).expect("serialize");
        let parsed: ConversationState = serde_json::from_str(&text).expect("parse");
        assert_eq!(parsed, state);
        assert_eq!(parsed.turns, 2);
        assert_eq!(parsed.pending_gap(), Some("what is the kidney?"));
    }
}
