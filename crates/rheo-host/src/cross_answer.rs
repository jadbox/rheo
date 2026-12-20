//! Cross-projection answer envelope with a causal active-information receipt.
//!
//! The bounded query answers through `rheo_effect::Envelope`, including the
//! certified connector, derivation path, and both source spans/digests. The
//! counterfactual masks the candidate connector and rebuilds the envelope;
//! only a changed envelope digest is causal. An unused or masked-free
//! connector leaves the digest unchanged and is labelled `advisory`.

use rheo_effect::{Basis, Envelope, Json, Next};
use rheo_reason::cross_ledger::{
    CrossGap, CrossLedger, SemanticClaimCertificate, SemanticClaimNode,
};
use rheo_reason::holomovement::CounterfactualReceipt;

#[derive(Clone, Debug, PartialEq)]
pub struct CrossAnswer {
    pub query: String,
    pub envelope: Envelope,
    pub receipt: CounterfactualReceipt,
}

/// Answer one bounded cross-projection query and compare it with the same
/// ledger query while masking one connector.
pub fn answer_cross_projection(
    ledger: &CrossLedger,
    query: &str,
    candidate_connector: Option<&str>,
) -> CrossAnswer {
    answer_with_mask(ledger, query, candidate_connector)
}

/// Rebuild the envelope and receipt from the current ledger. Changed source
/// digests or a tampered receipt invalidate the answer.
pub fn replay_cross_answer(ledger: &CrossLedger, answer: &CrossAnswer) -> bool {
    let baseline_digest = envelope_digest(&answer.envelope);
    if baseline_digest != answer.receipt.baseline_digest {
        return false;
    }
    let candidate = if answer.receipt.candidate.is_empty() {
        None
    } else {
        Some(answer.receipt.candidate.as_str())
    };
    let fresh = answer_with_mask(ledger, &answer.query, candidate);
    if fresh != *answer {
        return false;
    }
    match fresh.receipt.status.as_str() {
        "causal" => {
            fresh.receipt.causal
                && fresh.receipt.baseline_digest != fresh.receipt.counterfactual_digest
                && !fresh.receipt.changed_artifacts.is_empty()
        }
        "advisory" => {
            !fresh.receipt.causal
                && fresh.receipt.baseline_digest == fresh.receipt.counterfactual_digest
                && fresh.receipt.changed_artifacts.is_empty()
        }
        _ => false,
    }
}

pub fn cross_answer_envelope_digest(answer: &CrossAnswer) -> String {
    envelope_digest(&answer.envelope)
}

fn answer_with_mask(
    ledger: &CrossLedger,
    query: &str,
    candidate_connector: Option<&str>,
) -> CrossAnswer {
    let baseline_result = ledger.query_claim_distinction(query);
    let baseline_envelope = result_envelope(query, &baseline_result);
    let baseline_digest = envelope_digest(&baseline_envelope);
    let selected = baseline_result
        .as_ref()
        .ok()
        .map(|certificate| certificate.connector.id.clone());
    let candidate = candidate_connector
        .map(str::to_string)
        .or(selected)
        .unwrap_or_default();
    let counterfactual_result = if candidate.is_empty() {
        baseline_result.clone()
    } else {
        ledger.query_claim_distinction_masked(query, Some(&candidate))
    };
    let counterfactual_envelope = result_envelope(query, &counterfactual_result);
    let counterfactual_digest = envelope_digest(&counterfactual_envelope);
    let changed_artifacts = if baseline_digest != counterfactual_digest {
        let mut changed = vec!["cross_envelope".to_string()];
        if let Ok(certificate) = &baseline_result {
            changed.push(format!("connector:{}", certificate.connector.id));
            changed.push(format!("prose:{}", certificate.prose.id));
            changed.push(format!("code:{}", certificate.code.id));
        }
        changed
    } else {
        Vec::new()
    };
    let receipt = CounterfactualReceipt::measure(
        candidate.clone(),
        baseline_digest,
        counterfactual_digest,
        changed_artifacts,
        |causal, baseline_digest, _| {
            if causal {
                if let Ok(certificate) = &baseline_result {
                    format!(
                        "masking connector `{}` removed the lawful cross-projection certificate `{}` from the answer envelope",
                        certificate.connector.id, certificate.digest
                    )
                } else {
                    format!(
                        "masking connector `{candidate}` changed the cross-projection answer envelope digest"
                    )
                }
            } else if candidate.is_empty() {
                format!(
                    "no cross-projection connector was selected; the refusal envelope is unchanged ({baseline_digest})"
                )
            } else {
                format!(
                    "masking connector `{candidate}` did not change the cross-projection answer envelope digest ({baseline_digest})"
                )
            }
        },
    );
    CrossAnswer {
        query: query.to_string(),
        envelope: baseline_envelope,
        receipt,
    }
}

fn envelope_digest(envelope: &Envelope) -> String {
    format!("{:016x}", rheo_effect::document_hash(&envelope.render()))
}

fn node_row(label: &str, node: &SemanticClaimNode) -> Json {
    Json::object(vec![
        ("label", Json::string(label)),
        ("id", Json::string(&node.id)),
        ("projection", Json::string(node.projection.label())),
        ("subject", Json::string(&node.subject)),
        ("predicate", Json::string(&node.predicate)),
        (
            "object",
            Json::string(node.object.clone().unwrap_or_default()),
        ),
        ("polarity", Json::bool(node.polarity)),
        ("source", Json::string(&node.source)),
        ("span", Json::string(&node.span)),
        ("source_digest", Json::string(&node.source_digest)),
        (
            "form_key",
            Json::string(node.form_key.clone().unwrap_or_default()),
        ),
    ])
}

fn result_envelope(query: &str, result: &Result<SemanticClaimCertificate, CrossGap>) -> Envelope {
    match result {
        Ok(certificate) => {
            let mut rows = vec![
                Json::object(vec![
                    ("label", Json::string("query")),
                    ("detail", Json::string(query)),
                ]),
                node_row("prose", &certificate.prose),
                node_row("code", &certificate.code),
                Json::object(vec![
                    ("label", Json::string("connector")),
                    ("id", Json::string(&certificate.connector.id)),
                    ("rule", Json::string(&certificate.connector.rule)),
                    (
                        "differences",
                        Json::number(certificate.connector.differences),
                    ),
                    (
                        "common_atoms",
                        Json::array(
                            certificate
                                .connector
                                .common_atoms
                                .iter()
                                .map(Json::string)
                                .collect(),
                        ),
                    ),
                ]),
                Json::object(vec![
                    ("label", Json::string("certificate")),
                    ("distinction", Json::string(&certificate.distinction)),
                    ("digest", Json::string(&certificate.digest)),
                ]),
            ];
            for edge in &certificate.edges {
                rows.push(Json::object(vec![
                    ("label", Json::string("edge")),
                    ("from", Json::string(&edge.from)),
                    ("to", Json::string(&edge.to)),
                    ("rule", Json::string(&edge.rule)),
                ]));
            }
            Envelope::rows(Some(format!("cross:{query}")), Basis::Declared, rows)
        }
        Err(gap) => Envelope::refused(
            Some(format!("cross:{query}")),
            Basis::Declared,
            gap.kind.code(),
            &gap.detail,
            Next::question(
                "Supply source-attested prose and code forms that join through cross_order",
            ),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_reason::cross_ledger::source_digest;

    fn ledger() -> CrossLedger {
        let prose = "returns 1 when x > 10; otherwise 0";
        let spec = rheo_reason::spec::project_prose("doc.md", prose).expect("prose spec");
        let core = rheo_reason::synth_body::body_from_spec(&spec)
            .expect("body")
            .lower();
        let mut ledger = CrossLedger::new();
        ledger
            .add_prose_spec("doc.md", "line 1", &source_digest(prose), &spec)
            .expect("prose form");
        ledger
            .add_code_core(
                "src/lib.rs",
                "line 1",
                &source_digest("fn classify(x: i64) -> i64 { if x > 10 { 1 } else { 0 } }"),
                "classify",
                "`classify` returns `1` when `x > 10`; otherwise `0`.",
                &core,
            )
            .expect("code form");
        ledger
    }

    #[test]
    fn cross_answer_envelope_is_causal_and_replays() {
        let ledger = ledger();
        let answer = answer_cross_projection(&ledger, "otherwise", None);
        assert_eq!(answer.receipt.status, "causal");
        assert!(answer.receipt.causal);
        assert_ne!(
            answer.receipt.baseline_digest,
            answer.receipt.counterfactual_digest
        );
        assert_eq!(
            answer.receipt.changed_artifacts.first().map(String::as_str),
            Some("cross_envelope")
        );
        assert_eq!(
            answer.envelope.reason_code,
            "answered",
            "{}",
            answer.envelope.render()
        );
        let rendered = answer.envelope.render();
        assert!(rendered.contains("cross_"), "{rendered}");
        assert!(rendered.contains("doc.md"), "{rendered}");
        assert!(rendered.contains("src/lib.rs"), "{rendered}");
        assert!(rendered.contains("prose_spec_in_cross_order"), "{rendered}");
        assert!(rendered.contains("code_core_in_cross_order"), "{rendered}");
        assert!(rendered.contains("prose"), "{rendered}");
        assert!(rendered.contains("code"), "{rendered}");
        assert!(replay_cross_answer(&ledger, &answer));
        let digest = cross_answer_envelope_digest(&answer);
        assert_eq!(digest, answer.receipt.baseline_digest);

        let mut stale = ledger.clone();
        stale
            .add_code_core(
                "src/lib.rs",
                "line 1",
                &source_digest("changed source"),
                "classify",
                "`classify` returns `1` when `x > 10`; otherwise `0`.",
                &rheo_reason::synth_body::body_from_spec(
                    &rheo_reason::spec::project_prose(
                        "doc.md",
                        "returns 1 when x > 10; otherwise 0",
                    )
                    .expect("spec"),
                )
                .expect("body")
                .lower(),
            )
            .expect("stale form");
        assert!(!replay_cross_answer(&stale, &answer));
    }

    #[test]
    fn unused_connector_is_advisory_and_refusals_are_replayable() {
        let ledger = ledger();
        let unused = answer_cross_projection(&ledger, "otherwise", Some("cross_unused"));
        assert_eq!(unused.receipt.status, "advisory");
        assert!(!unused.receipt.causal);
        assert_eq!(
            unused.receipt.baseline_digest,
            unused.receipt.counterfactual_digest
        );
        assert!(unused.receipt.changed_artifacts.is_empty());
        assert!(unused.receipt.witness.contains("did not change"));
        assert!(replay_cross_answer(&ledger, &unused));

        let refused = answer_cross_projection(&ledger, "missing_distinction", None);
        assert_eq!(refused.receipt.status, "advisory");
        assert!(!refused.receipt.causal);
        assert_eq!(refused.envelope.reason_code, "missing_prose_support");
        assert!(replay_cross_answer(&ledger, &refused));

        let mut tampered = unused.clone();
        tampered.receipt.status = "causal".to_string();
        assert!(!replay_cross_answer(&ledger, &tampered));
    }
}
