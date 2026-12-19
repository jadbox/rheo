//! Cited answer composition: one visible derivation from spans.
//!
//! Definitions, procedures, contrasts, and passage fallbacks project to typed
//! steps. Every step carries its exact source quote and stable proof id; a
//! missing claim, gap, or unsupported composition is named in `gaps`. A
//! composition with an unspanned step is invalid.

use super::reply::{Contrast, Reply, Verdict};
use rheo_reason::reader_cert::source_proof;
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpanRef {
    pub page: usize,
    pub quote: String,
    pub proof: String,
}

impl SpanRef {
    fn new(page: usize, quote: &str, proof: Option<&str>) -> Self {
        Self {
            page,
            quote: quote.to_string(),
            proof: proof
                .map(str::to_string)
                .unwrap_or_else(|| source_proof(page, quote)),
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "page": self.page,
            "quote": self.quote,
            "proof": self.proof,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompositionStep {
    pub role: String,
    pub index: usize,
    pub marker: Option<String>,
    pub text: String,
    pub span: SpanRef,
}

impl CompositionStep {
    fn to_json(&self) -> Value {
        json!({
            "role": self.role,
            "index": self.index,
            "marker": self.marker,
            "text": self.text,
            "span": self.span.to_json(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composition {
    /// `definition`, `procedure`, `contrast`, `passages`, `comparison`,
    /// `answer`, `unknown`, or `refused`.
    pub kind: String,
    /// `composed`, `partial`, `fallback`, `unknown`, or `refused`.
    pub status: String,
    pub steps: Vec<CompositionStep>,
    pub gaps: Vec<String>,
}

impl Composition {
    pub fn validate(&self) -> Result<(), String> {
        for (index, step) in self.steps.iter().enumerate() {
            if step.text.trim().is_empty() {
                return Err(format!("composition step {index} has empty text"));
            }
            if step.span.quote.trim().is_empty() {
                return Err(format!("composition step {index} has no source quote span"));
            }
            if step.span.proof.trim().is_empty() {
                return Err(format!("composition step {index} has no proof span"));
            }
            if step.span.page == 0 {
                return Err(format!("composition step {index} has no page span"));
            }
        }
        if self.kind == "definition" && self.status == "composed" && self.steps.is_empty() {
            return Err("a composed definition needs at least one claim step".to_string());
        }
        if self.kind == "procedure" && self.status == "composed" && self.steps.len() < 2 {
            return Err("a composed procedure needs at least two attested steps".to_string());
        }
        if matches!(self.status.as_str(), "partial" | "fallback") && self.gaps.is_empty() {
            return Err(format!(
                "a {} composition must name its missing or fallback gap",
                self.status
            ));
        }
        Ok(())
    }

    pub fn to_json(&self) -> Value {
        json!({
            "kind": self.kind,
            "status": self.status,
            "steps": self.steps.iter().map(CompositionStep::to_json).collect::<Vec<_>>(),
            "gaps": self.gaps,
        })
    }
}

impl Reply {
    /// Project this reply as a visible composition from source spans.
    pub fn composition(&self) -> Composition {
        match &self.verdict {
            Verdict::Definition {
                claims, evidence, ..
            } => {
                let steps = claims
                    .iter()
                    .enumerate()
                    .map(|(index, claim)| CompositionStep {
                        role: "definition".to_string(),
                        index: index + 1,
                        marker: None,
                        text: format!("{} = {}", claim.subject, claim.object),
                        span: SpanRef::new(claim.page, &claim.sentence, None),
                    })
                    .collect::<Vec<_>>();
                let mut gaps = Vec::new();
                if steps.is_empty() {
                    gaps.push("no attested definition claim".to_string());
                }
                if steps.is_empty() && !evidence.is_empty() {
                    gaps.push("only mention evidence is attested".to_string());
                }
                gaps.extend(
                    self.notes
                        .iter()
                        .filter(|note| note.starts_with("contradicted:"))
                        .cloned(),
                );
                Composition {
                    kind: "definition".to_string(),
                    status: if steps.is_empty() {
                        "partial"
                    } else {
                        "composed"
                    }
                    .to_string(),
                    steps,
                    gaps,
                }
            }
            Verdict::Procedure {
                topic,
                steps,
                complete,
            } => {
                let steps = steps
                    .iter()
                    .enumerate()
                    .map(|(index, step)| CompositionStep {
                        role: "step".to_string(),
                        index: index + 1,
                        marker: step.marker.clone(),
                        text: step.sentence.clone(),
                        span: SpanRef::new(step.page, &step.sentence, None),
                    })
                    .collect::<Vec<_>>();
                let mut gaps = self.notes.clone();
                if !complete && !gaps.iter().any(|gap| gap.contains("step")) {
                    gaps.push(format!("incomplete procedure: {topic}"));
                }
                if steps.len() < 2 && gaps.is_empty() {
                    gaps.push(format!("fewer than two attested steps for {topic}"));
                }
                Composition {
                    kind: "procedure".to_string(),
                    status: if *complete && steps.len() >= 2 {
                        "composed"
                    } else {
                        "partial"
                    }
                    .to_string(),
                    steps,
                    gaps,
                }
            }
            Verdict::Consistency { contrasts, .. } if !contrasts.is_empty() => {
                contrast_composition(contrasts)
            }
            Verdict::Passages { rows, .. } => {
                let steps = rows
                    .iter()
                    .enumerate()
                    .map(|(index, row)| CompositionStep {
                        role: "passage".to_string(),
                        index: index + 1,
                        marker: None,
                        text: row.sentence.clone(),
                        span: SpanRef::new(row.page, &row.sentence, row.proof.as_deref()),
                    })
                    .collect::<Vec<_>>();
                let mut gaps = self.notes.clone();
                if !gaps.iter().any(|gap| gap.contains("not a procedure")) {
                    gaps.push("passages, not a procedure".to_string());
                }
                Composition {
                    kind: "passages".to_string(),
                    status: "fallback".to_string(),
                    steps,
                    gaps,
                }
            }
            Verdict::Comparison {
                left,
                right,
                left_only,
                right_only,
                ..
            } => {
                let mut steps = Vec::new();
                for evidence in left_only {
                    steps.push(CompositionStep {
                        role: format!("only_in_{}", left.label),
                        index: steps.len() + 1,
                        marker: None,
                        text: evidence.quote.clone(),
                        span: SpanRef::new(
                            evidence.page,
                            &evidence.quote,
                            evidence.proof.as_deref(),
                        ),
                    });
                }
                for evidence in right_only {
                    steps.push(CompositionStep {
                        role: format!("only_in_{}", right.label),
                        index: steps.len() + 1,
                        marker: None,
                        text: evidence.quote.clone(),
                        span: SpanRef::new(
                            evidence.page,
                            &evidence.quote,
                            evidence.proof.as_deref(),
                        ),
                    });
                }
                Composition {
                    kind: "contrast".to_string(),
                    status: "composed".to_string(),
                    steps,
                    gaps: Vec::new(),
                }
            }
            Verdict::Unknown(reason) => Composition {
                kind: "unknown".to_string(),
                status: "unknown".to_string(),
                steps: Vec::new(),
                gaps: vec![reason.clone()],
            },
            Verdict::Refused(reason) => Composition {
                kind: "refused".to_string(),
                status: "refused".to_string(),
                steps: Vec::new(),
                gaps: vec![reason.clone()],
            },
            _ => {
                let steps = self
                    .rows()
                    .into_iter()
                    .enumerate()
                    .map(|(index, evidence)| CompositionStep {
                        role: "witness".to_string(),
                        index: index + 1,
                        marker: None,
                        text: evidence.quote.clone(),
                        span: SpanRef::new(
                            evidence.page,
                            &evidence.quote,
                            evidence.proof.as_deref(),
                        ),
                    })
                    .collect::<Vec<_>>();
                let mut gaps = self.notes.clone();
                if steps.is_empty() && !gaps.iter().any(|gap| gap.contains("no attested")) {
                    gaps.push("no attested witness span".to_string());
                }
                Composition {
                    kind: "answer".to_string(),
                    status: if steps.is_empty() {
                        "partial"
                    } else {
                        "composed"
                    }
                    .to_string(),
                    steps,
                    gaps,
                }
            }
        }
    }
}

/// A procedure assembled from one document by the reader's existing
/// `how_to` law, projected for multi-book evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttestedProcedure {
    pub topic: String,
    pub steps: Vec<super::reply::ProcedureStep>,
    pub complete: bool,
    pub gaps: Vec<String>,
}

/// Try to assemble a source-attested procedure from one document's text.
/// Returns `None` when the document yields no procedure; never synthesizes
/// steps from passages.
pub fn compose_procedure(
    text: &str,
    question: &str,
    wordnet: &crate::wordnet::WordNet,
) -> Option<AttestedProcedure> {
    let index = crate::index::build_filtered(text, None, Some(wordnet));
    let graph = crate::graph::build(text, &index, wordnet);
    let reply = super::reply_with_text(question, &index, &graph, wordnet, None, Some(text)).ok()?;
    let (topic, steps, complete) = match &reply.verdict {
        Verdict::Procedure {
            topic,
            steps,
            complete,
        } => (topic.clone(), steps.clone(), *complete),
        _ => return None,
    };
    if steps.len() < 2 {
        return None;
    }
    let gaps = reply.composition().gaps;
    Some(AttestedProcedure {
        topic,
        steps,
        complete,
        gaps,
    })
}

fn contrast_composition(contrasts: &[Contrast]) -> Composition {
    let mut steps = Vec::new();
    for contrast in contrasts {
        for (role, evidence) in [("left", &contrast.first), ("right", &contrast.second)] {
            steps.push(CompositionStep {
                role: format!("{role}:{}", contrast.subject),
                index: steps.len() + 1,
                marker: None,
                text: evidence.quote.clone(),
                span: SpanRef::new(evidence.page, &evidence.quote, evidence.proof.as_deref()),
            });
        }
    }
    Composition {
        kind: "contrast".to_string(),
        status: "composed".to_string(),
        steps,
        gaps: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::reply::{Definition, Row};

    fn definition_reply(claims: Vec<Definition>, evidence: Vec<Row>) -> Reply {
        Reply::new(
            "what is the liver?",
            Verdict::Definition {
                term: "liver".to_string(),
                claims,
                evidence,
            },
        )
    }

    #[test]
    fn a_definition_projects_to_cited_claim_steps() {
        let reply = definition_reply(
            vec![Definition {
                page: 3,
                sentence: "The liver is an organ that filters blood.".to_string(),
                subject: "The liver".to_string(),
                object: "an organ that filters blood".to_string(),
            }],
            Vec::new(),
        );
        let composition = reply.composition();
        assert_eq!(composition.kind, "definition");
        assert_eq!(composition.status, "composed");
        assert_eq!(composition.steps.len(), 1);
        assert_eq!(
            composition.steps[0].span.quote,
            "The liver is an organ that filters blood."
        );
        assert!(!composition.steps[0].span.proof.is_empty());
        assert_eq!(composition.steps[0].span.page, 3);
        composition.validate().expect("valid composition");
    }

    #[test]
    fn a_procedure_keeps_markers_and_names_a_missing_step() {
        let reply = Reply::new(
            "how do I bake bread?",
            Verdict::Procedure {
                topic: "bake bread".to_string(),
                steps: vec![
                    crate::query::reply::ProcedureStep {
                        page: 1,
                        sentence: "1. Preheat the oven.".to_string(),
                        marker: Some("1".to_string()),
                    },
                    crate::query::reply::ProcedureStep {
                        page: 1,
                        sentence: "3. Bake the bread.".to_string(),
                        marker: Some("3".to_string()),
                    },
                ],
                complete: false,
            },
        );
        let mut reply = reply;
        reply.notes.push("no attested step 2".to_string());
        let composition = reply.composition();
        assert_eq!(composition.kind, "procedure");
        assert_eq!(composition.status, "partial");
        assert_eq!(composition.steps.len(), 2);
        assert_eq!(composition.steps[1].marker.as_deref(), Some("3"));
        assert!(
            composition
                .gaps
                .iter()
                .any(|gap| gap == "no attested step 2")
        );
        composition.validate().expect("valid partial procedure");
    }

    #[test]
    fn a_contrast_projects_both_sides_with_spans() {
        let reply = Reply::new(
            "is the door open?",
            Verdict::Consistency {
                checked: 2,
                kind: crate::query::reply::ConsistencyKind::List,
                pairs: Vec::new(),
                temporal: Vec::new(),
                contrasts: vec![Contrast {
                    subject: "door".to_string(),
                    first: crate::query::reply::Evidence {
                        page: 1,
                        quote: "The door is open.".to_string(),
                        id: None,
                        proof: None,
                        support: rheo_reason::support::Support::provenance(),
                    },
                    second: crate::query::reply::Evidence {
                        page: 2,
                        quote: "The door is closed.".to_string(),
                        id: None,
                        proof: None,
                        support: rheo_reason::support::Support::provenance(),
                    },
                }],
                numeric: Vec::new(),
            },
        );
        let composition = reply.composition();
        assert_eq!(composition.kind, "contrast");
        assert_eq!(composition.steps.len(), 2);
        assert_eq!(composition.steps[0].span.page, 1);
        assert_eq!(composition.steps[1].span.page, 2);
        composition.validate().expect("valid contrast");
    }

    #[test]
    fn a_passage_fallback_names_its_gap_and_an_unspanned_step_is_refused() {
        let reply = Reply::new(
            "how do I bake bread?",
            Verdict::Passages {
                term: "bake bread".to_string(),
                rows: vec![Row {
                    label: "bake bread".to_string(),
                    page: 2,
                    sentence: "Bread is baked in an oven.".to_string(),
                    proof: None,
                }],
            },
        );
        let mut reply = reply;
        reply.notes.push("passages, not a procedure".to_string());
        let composition = reply.composition();
        assert_eq!(composition.kind, "passages");
        assert_eq!(composition.status, "fallback");
        assert!(
            composition
                .gaps
                .iter()
                .any(|gap| gap.contains("not a procedure"))
        );
        composition.validate().expect("valid fallback");
        let mut broken = composition.clone();
        broken.steps[0].span.quote.clear();
        assert!(
            broken.validate().is_err(),
            "an unspanned composition step must refuse"
        );
    }

    #[test]
    fn unknown_and_refused_keep_their_named_gap() {
        let unknown = Reply::unknown("what is X?", "no definition for `X`").composition();
        assert_eq!(unknown.kind, "unknown");
        assert_eq!(unknown.gaps, vec!["no definition for `X`"]);
        unknown.validate().expect("valid unknown");
        let refused = Reply::refused("what is X?", "unsupported shape").composition();
        assert_eq!(refused.kind, "refused");
        refused.validate().expect("valid refusal");
    }
}
