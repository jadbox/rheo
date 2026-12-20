//! One answer envelope projected from any reader or act.
//!
//! Question answering, proof, planning, codegen, and repair may carry
//! different payload IRs, but they return one checked shape: status, claim,
//! support, witness, scope/falsifier, active forms, and a named missing link or
//! refusal. The envelope is itself a round-tripping field projection.

use crate::field::{Cell, Field, Scope};
use crate::field_views::FieldProjection;
use crate::reading::ReadingResolution;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnswerStatus {
    Proved,
    Supported,
    Hypothetical,
    Unknown,
    Refused,
}

impl AnswerStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Proved => "proved",
            Self::Supported => "supported",
            Self::Hypothetical => "hypothetical",
            Self::Unknown => "unknown",
            Self::Refused => "refused",
        }
    }

    pub fn from_label(label: &str) -> Result<Self, String> {
        match label {
            "proved" => Ok(Self::Proved),
            "supported" => Ok(Self::Supported),
            "hypothetical" => Ok(Self::Hypothetical),
            "unknown" => Ok(Self::Unknown),
            "refused" => Ok(Self::Refused),
            other => Err(format!("answer envelope: unknown status `{other}`")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnswerEnvelope {
    pub status: AnswerStatus,
    pub claim: String,
    pub support: Vec<String>,
    pub witness: Option<String>,
    pub scope: Scope,
    pub active_forms: Vec<String>,
    pub missing: Option<String>,
    pub refusal: Option<String>,
}

impl AnswerEnvelope {
    pub fn new(status: AnswerStatus, claim: impl Into<String>) -> Self {
        Self {
            status,
            claim: claim.into(),
            support: Vec::new(),
            witness: None,
            scope: Scope::default(),
            active_forms: Vec::new(),
            missing: None,
            refusal: None,
        }
    }

    pub fn with_support(mut self, support: Vec<String>) -> Self {
        self.support = support;
        self
    }

    pub fn with_witness(mut self, witness: impl Into<String>) -> Self {
        self.witness = Some(witness.into());
        self
    }

    pub fn with_scope(mut self, scope: Scope) -> Self {
        self.scope = scope;
        self
    }

    pub fn with_active_forms(mut self, forms: Vec<String>) -> Self {
        self.active_forms = forms;
        self
    }

    pub fn with_missing(mut self, missing: impl Into<String>) -> Self {
        self.missing = Some(missing.into());
        self
    }

    pub fn refused(claim: impl Into<String>, reason: impl Into<String>) -> Self {
        let mut envelope = Self::new(AnswerStatus::Refused, claim);
        envelope.refusal = Some(reason.into());
        envelope
    }

    /// One reading result as an answer envelope.
    pub fn from_reading(claim: &str, resolution: &ReadingResolution) -> Self {
        match resolution {
            ReadingResolution::Chosen(candidate) => {
                let mut envelope = Self::new(AnswerStatus::Supported, claim)
                    .with_support(candidate.required.clone());
                if let Some(span) = &candidate.span {
                    envelope = envelope.with_witness(format!("{}:{}", span.source, span.line));
                }
                envelope
            }
            ReadingResolution::Frontier(ids) => Self::refused(
                claim,
                format!("unresolved reading frontier: {}", ids.join(", ")),
            ),
            ReadingResolution::Refused(reason) => Self::refused(claim, reason.clone()),
        }
    }

    /// Propositional SAT outcome as the shared envelope.
    pub fn from_propositional(outcome: &crate::propositional::Outcome, claim: &str) -> Self {
        let support = outcome
            .premises
            .iter()
            .map(|line| format!("p{line}"))
            .collect();
        match outcome.truth {
            crate::propositional::Truth::True | crate::propositional::Truth::False => {
                Self::new(AnswerStatus::Proved, claim).with_support(support)
            }
            crate::propositional::Truth::Uncertain => Self::new(AnswerStatus::Unknown, claim)
                .with_support(support)
                .with_missing("premises entail neither the statement nor its negation"),
        }
    }

    /// First-order tableau/model-pair outcome as the shared envelope.
    pub fn from_first_order(outcome: &crate::first_order::Outcome, claim: &str) -> Self {
        let support = outcome
            .premises
            .iter()
            .map(|line| format!("p{line}"))
            .collect();
        let status = match outcome.truth {
            crate::propositional::Truth::True | crate::propositional::Truth::False => {
                AnswerStatus::Proved
            }
            crate::propositional::Truth::Uncertain => AnswerStatus::Unknown,
        };
        let mut envelope = Self::new(status, claim)
            .with_support(support)
            .with_witness(outcome.proof_witness.digest.clone());
        if status == AnswerStatus::Unknown && !outcome.missing_links.is_empty() {
            envelope.missing = Some(
                outcome
                    .missing_links
                    .iter()
                    .map(|link| format!("{link:?}"))
                    .collect::<Vec<_>>()
                    .join("; "),
            );
        }
        envelope
    }
}

fn answer_scalar(field: &mut Field, path: Vec<String>, value: impl Into<String>, contact: bool) {
    field.observe(
        Cell::new(path, value)
            .with_law("answer:envelope")
            .with_contact(contact),
    );
}

fn answer_list(field: &mut Field, name: &str, items: &[String]) {
    for (index, item) in items.iter().enumerate() {
        answer_scalar(
            field,
            vec!["answer".to_string(), name.to_string(), index.to_string()],
            item.clone(),
            false,
        );
    }
}

impl FieldProjection for AnswerEnvelope {
    fn project_into(&self, field: &mut Field) {
        answer_scalar(
            field,
            vec!["answer".to_string(), "status".to_string()],
            self.status.label(),
            false,
        );
        answer_scalar(
            field,
            vec!["answer".to_string(), "claim".to_string()],
            self.claim.clone(),
            true,
        );
        answer_list(field, "support", &self.support);
        answer_list(field, "active_form", &self.active_forms);
        if let Some(witness) = &self.witness {
            answer_scalar(
                field,
                vec!["answer".to_string(), "witness".to_string()],
                witness.clone(),
                false,
            );
        }
        if let Some(missing) = &self.missing {
            answer_scalar(
                field,
                vec!["answer".to_string(), "missing".to_string()],
                missing.clone(),
                false,
            );
        }
        if let Some(refusal) = &self.refusal {
            answer_scalar(
                field,
                vec!["answer".to_string(), "refusal".to_string()],
                refusal.clone(),
                false,
            );
        }
        for (name, items) in [
            ("context", &self.scope.context),
            ("guard", &self.scope.guards),
            ("exclusion", &self.scope.exclusions),
        ] {
            for (index, item) in items.iter().enumerate() {
                answer_scalar(
                    field,
                    vec![
                        "answer".to_string(),
                        "scope".to_string(),
                        name.to_string(),
                        index.to_string(),
                    ],
                    item.clone(),
                    false,
                );
            }
        }
        if let Some(falsifier) = &self.scope.falsifier {
            answer_scalar(
                field,
                vec![
                    "answer".to_string(),
                    "scope".to_string(),
                    "falsifier".to_string(),
                ],
                falsifier.clone(),
                false,
            );
        }
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let mut cells: BTreeMap<Vec<String>, &Cell> = BTreeMap::new();
        for (_, cell) in field.cells() {
            if cell.path.first().map(String::as_str) != Some("answer") {
                continue;
            }
            if let Some(existing) = cells.insert(cell.path.clone(), cell)
                && existing.label != cell.label
            {
                return Err(format!(
                    "answer envelope: conflicting cells at `{:?}`",
                    cell.path
                ));
            }
        }
        let scalar = |name: &str| -> Option<String> {
            cells
                .get(&vec!["answer".to_string(), name.to_string()])
                .map(|cell| cell.label.clone())
        };
        let status = AnswerStatus::from_label(
            scalar("status")
                .ok_or_else(|| "answer envelope: missing status".to_string())?
                .as_str(),
        )?;
        let claim = scalar("claim").ok_or_else(|| "answer envelope: missing claim".to_string())?;
        let list = |name: &str| -> Result<Vec<String>, String> {
            let mut items: BTreeMap<usize, String> = BTreeMap::new();
            for (path, cell) in &cells {
                if path.len() == 3 && path[0] == "answer" && path[1] == name {
                    let index = path[2]
                        .parse::<usize>()
                        .map_err(|_| format!("answer envelope: invalid `{name}` index"))?;
                    items.insert(index, cell.label.clone());
                }
            }
            let mut out = Vec::new();
            for index in 0..items.len() {
                out.push(
                    items
                        .get(&index)
                        .cloned()
                        .ok_or_else(|| format!("answer envelope: gap in `{name}`"))?,
                );
            }
            Ok(out)
        };
        // Scope list names live under `answer/scope/<name>/<index>`, not
        // `answer/<name>/<index>`; collect them explicitly.
        let scope_list = |name: &str| -> Result<Vec<String>, String> {
            let mut items: BTreeMap<usize, String> = BTreeMap::new();
            for (path, cell) in &cells {
                if path.len() == 4 && path[0] == "answer" && path[1] == "scope" && path[2] == name {
                    let index = path[3]
                        .parse::<usize>()
                        .map_err(|_| format!("answer envelope: invalid `{name}` index"))?;
                    items.insert(index, cell.label.clone());
                }
            }
            let mut out = Vec::new();
            for index in 0..items.len() {
                out.push(
                    items
                        .get(&index)
                        .cloned()
                        .ok_or_else(|| format!("answer envelope: gap in scope `{name}`"))?,
                );
            }
            Ok(out)
        };
        let scope = Scope {
            context: scope_list("context")?,
            guards: scope_list("guard")?,
            exclusions: scope_list("exclusion")?,
            falsifier: cells
                .get(&vec![
                    "answer".to_string(),
                    "scope".to_string(),
                    "falsifier".to_string(),
                ])
                .map(|cell| cell.label.clone()),
        };
        Ok(Self {
            status,
            claim,
            support: list("support")?,
            witness: scalar("witness"),
            scope,
            active_forms: list("active_form")?,
            missing: scalar("missing"),
            refusal: scalar("refusal"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answer_envelope_round_trips_through_field_and_refuses_after_retraction() {
        let envelope = AnswerEnvelope::new(AnswerStatus::Supported, "the lamp is on")
            .with_support(vec!["p1".to_string(), "p2".to_string()])
            .with_witness("witness:abc")
            .with_scope(Scope {
                context: vec!["kitchen".to_string()],
                guards: vec!["lamp is wired".to_string()],
                exclusions: vec!["power cut".to_string()],
                falsifier: Some("lamp is off".to_string()),
            })
            .with_active_forms(vec!["lamp_form".to_string()]);
        let mut field = Field::new();
        envelope.project_into(&mut field);
        let replayed =
            AnswerEnvelope::from_field(&Field::replay(field.events())).expect("envelope replay");
        assert_eq!(replayed, envelope);
        let claim_key = field
            .cells()
            .find(|(_, cell)| {
                cell.path.len() == 2 && cell.path[0] == "answer" && cell.path[1] == "claim"
            })
            .map(|(key, _)| key.clone())
            .expect("claim cell");
        let mut retracted = field;
        assert!(retracted.retract(&claim_key, "claim withdrawn"));
        assert!(AnswerEnvelope::from_field(&retracted).is_err());
    }

    #[test]
    fn reader_outcomes_and_reading_resolutions_share_one_envelope() {
        let chose = AnswerEnvelope::from_reading(
            "the lamp is on",
            &ReadingResolution::Chosen(
                crate::reading::CandidateCut::new("cut", "lamp")
                    .requiring(&["the lamp is on"])
                    .at("doc.md", 1),
            ),
        );
        assert_eq!(chose.status, AnswerStatus::Supported);
        assert_eq!(chose.witness.as_deref(), Some("doc.md:1"));
        let frontier = AnswerEnvelope::from_reading(
            "the lamp is on",
            &ReadingResolution::Frontier(vec!["a".to_string(), "b".to_string()]),
        );
        assert_eq!(frontier.status, AnswerStatus::Refused);
        assert!(
            frontier
                .refusal
                .as_deref()
                .is_some_and(|reason| reason.contains("frontier"))
        );
        let prop = crate::propositional::evaluate_document(
            "It is a fact that if it is raining, then the ground is wet.\nIt is not true that the ground is wet.",
            "It is raining.",
        )
        .expect("propositional outcome");
        let envelope = AnswerEnvelope::from_propositional(&prop, "It is raining.");
        assert_eq!(envelope.status, AnswerStatus::Proved);
        let first = crate::first_order::evaluate_document(
            "If it is raining, then the ground is wet.\nIt is raining.",
            "The ground is wet.",
        )
        .expect("first-order outcome");
        let envelope = AnswerEnvelope::from_first_order(&first, "The ground is wet.");
        assert_eq!(envelope.status, AnswerStatus::Proved);
        assert!(envelope.witness.is_some());
    }
}
