//! Phase 11.1 (decision 0201): the response projection IR over `Envelope`.
//!
//! A `Response` is a deterministic projection of an `Envelope` (status, basis,
//! rows/artifact/plan, reason, `next`). It may add dialogue acts and an
//! optional declared stance; it never mutates `next` or the envelope's bases,
//! and never adds a factual atom.

use crate::{Basis, Body, Envelope, Status};

pub mod catalog;
pub mod frames;
pub mod render;

pub use catalog::{
    Frame, Guard, IntentMatch, ResponseCatalog, ResponseContext, ResponseKind, default_catalog,
};

/// Epistemic tier carried separately from `Basis` (provenance): Neon 11.0a
/// seam fix so `Basis` stays pure source attribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseTier {
    Observed,
    Inferred,
    Declared,
    Unknown,
}

impl ResponseTier {
    pub fn canonical(self) -> plugin_api::Tier {
        match self {
            Self::Observed => plugin_api::Tier::Observed,
            Self::Inferred => plugin_api::Tier::Inferred,
            Self::Declared => plugin_api::Tier::Declared,
            Self::Unknown => plugin_api::Tier::Unknown,
        }
    }

    pub fn from_canonical(tier: plugin_api::Tier) -> Option<Self> {
        match tier {
            plugin_api::Tier::Observed => Some(Self::Observed),
            plugin_api::Tier::Inferred => Some(Self::Inferred),
            plugin_api::Tier::Declared => Some(Self::Declared),
            plugin_api::Tier::Unknown => Some(Self::Unknown),
            _ => None,
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Self::from_canonical(plugin_api::Tier::from_label(label)?)
    }

    pub fn label(self) -> &'static str {
        self.canonical().label()
    }
}

/// A declared persona stance: tagged, never a claim, never in the ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stance {
    Neutral,
    Cordial,
}

impl Stance {
    pub fn label(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Cordial => "cordial",
        }
    }
}

/// One dialogue act in a response turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Inform,
    Derive,
    Refuse,
    Clarify,
    Solicit,
    Acknowledge,
    Evaluate(Stance),
}

impl Act {
    pub fn label(self) -> &'static str {
        match self {
            Self::Inform => "inform",
            Self::Derive => "derive",
            Self::Refuse => "refuse",
            Self::Clarify => "clarify",
            Self::Solicit => "solicit",
            Self::Acknowledge => "acknowledge",
            Self::Evaluate(Stance::Neutral) => "evaluate:neutral",
            Self::Evaluate(Stance::Cordial) => "evaluate:cordial",
        }
    }
}

/// A deterministic response projection of one `Envelope`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub acts: Vec<Act>,
    pub text: String,
    pub cited: Vec<Basis>,
    pub next: Vec<String>,
    /// Optional Data-register observations, tier-labelled or span-grounded.
    pub insights: Vec<String>,
    /// Optional concrete, falsifiable follow-up questions (2..=3 when present).
    pub suggested_follow_ups: Vec<String>,
}

impl Response {
    /// Attach validated Data-register guidance to a rendered response.
    pub fn with_guidance(
        mut self,
        insights: Vec<String>,
        suggested_follow_ups: Vec<String>,
    ) -> Result<Self, String> {
        if insights.len() > catalog::MAX_INSIGHTS {
            return Err(format!(
                "guidance_limit: at most {} insight(s)",
                catalog::MAX_INSIGHTS
            ));
        }
        if suggested_follow_ups.len() > catalog::MAX_FOLLOW_UPS {
            return Err(format!(
                "guidance_limit: at most {} follow-up(s)",
                catalog::MAX_FOLLOW_UPS
            ));
        }
        for text in insights.iter().chain(&suggested_follow_ups) {
            if text.trim().is_empty() {
                return Err("guidance_empty: empty guidance text".to_string());
            }
            render::check_data_register(text)?;
        }
        self.insights = insights;
        self.suggested_follow_ups = suggested_follow_ups;
        Ok(self)
    }
}

impl Response {
    /// Project an `Envelope` into a baseline `Response` without inventing any
    /// claim or dropping `next` or `cited` bases.
    pub fn from_envelope(envelope: &Envelope, tier: ResponseTier) -> Self {
        let mut acts = Vec::new();
        let text = match envelope.status() {
            Status::Ok => {
                if tier == ResponseTier::Inferred {
                    acts.push(Act::Derive);
                } else {
                    acts.push(Act::Inform);
                }
                if !envelope.next.is_empty() {
                    acts.push(Act::Solicit);
                }
                body_summary(&envelope.body)
            }
            Status::Refused => {
                acts.push(Act::Refuse);
                format!("{}: {}", envelope.reason_code, envelope.reason)
            }
            Status::Unknown => {
                if envelope.reason_code == "clarify" {
                    acts.push(Act::Clarify);
                } else {
                    acts.push(Act::Refuse);
                }
                if !envelope.next.is_empty() {
                    acts.push(Act::Solicit);
                }
                if envelope.reason.is_empty() {
                    envelope.reason_code.clone()
                } else {
                    format!("{}: {}", envelope.reason_code, envelope.reason)
                }
            }
        };
        let mut cited = Vec::new();
        if envelope.source != Basis::None {
            cited.push(envelope.source.clone());
        }
        if let Body::Artifact(artifact) = &envelope.body {
            for basis in &artifact.basis {
                if *basis != Basis::None && !cited.contains(basis) {
                    cited.push(basis.clone());
                }
            }
        }
        Self {
            acts,
            text,
            cited,
            next: envelope.next.clone(),
            insights: Vec::new(),
            suggested_follow_ups: Vec::new(),
        }
    }
}

fn body_summary(body: &Body) -> String {
    match body {
        Body::Rows(rows) => rows
            .first()
            .map(|row| row.render())
            .unwrap_or_default(),
        Body::Artifact(artifact) => artifact.rendered.clone(),
        Body::Plan(plan) => format!(
            "plan: {} step(s), {} deferred, max_steps {}",
            plan.steps.len(),
            plan.deferred.len(),
            plan.max_steps
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Next, row};

    #[test]
    fn an_ok_envelope_projects_inform_and_preserves_basis_and_next() {
        let mut envelope = Envelope::rows(
            Some("doc.md".into()),
            Basis::Attested {
                source: "doc.md".into(),
                line: 3,
            },
            vec![row("answer", "The coffee is $4.")],
        );
        envelope.next = vec!["Would you like one?".into()];
        let response = Response::from_envelope(&envelope, ResponseTier::Observed);
        assert_eq!(response.acts, vec![Act::Inform, Act::Solicit]);
        assert_eq!(response.cited, vec![envelope.source.clone()]);
        assert_eq!(response.next, vec!["Would you like one?"]);
    }

    #[test]
    fn an_inferred_envelope_projects_derive_without_mutating_basis() {
        let envelope = Envelope::rows(
            None,
            Basis::Explicit {
                target: "syllogism.txt".into(),
            },
            vec![row("answer", "Socrates is mortal.")],
        );
        let response = Response::from_envelope(&envelope, ResponseTier::Inferred);
        assert_eq!(response.acts, vec![Act::Derive]);
        assert_eq!(response.cited, vec![envelope.source.clone()]);
        assert!(response.next.is_empty());
    }

    #[test]
    fn a_refused_envelope_projects_refuse_with_next_unchanged() {
        let envelope = Envelope::refused(
            None,
            Basis::None,
            "missing_target",
            "no document named",
            Next::command("rheo ask @doc.md <question>"),
        );
        let response = Response::from_envelope(&envelope, ResponseTier::Unknown);
        assert_eq!(response.acts, vec![Act::Refuse]);
        assert!(response.cited.is_empty());
        assert_eq!(response.next, vec!["rheo ask @doc.md <question>"]);
    }
}
