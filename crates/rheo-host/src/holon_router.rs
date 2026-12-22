//! Unified holon router, canonical prompt normalization, the "inclinate"
//! question-act fit gate, and non-commuting 1-shot operator chains.
//!
//! Inspired by Bohm & Hiley, *The Undivided Universe*:
//! - §15.3 (holomovement): one normalization/routing/enfoldment cycle instead
//!   of an ad-hoc waterfall of disconnected handlers.
//! - §15.7 (algebra of implicate order): ordered, non-commuting operator
//!   chains (`Verify -> Heal != Heal -> Verify`).
//! - §15.11 (super-implicate order): active higher-order forms constrain lower
//!   surface selection.
//! - §15.12 (re-collection & suspension): reject incidental mentions when a
//!   mechanism/function question lacks a function clause (`"inclinate"` gate).

use crate::privacy::{self, BlindedCandidate, PrivateEpisode, PrivateStore, StageOutcome};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

/// One canonicalized prompt shared across CLI, MCP, and `rheo-serve`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizedPrompt {
    pub raw: String,
    pub canonical: String,
    pub requested_shape: Option<String>,
    pub requested_count: Option<usize>,
    pub wants_json: bool,
    pub explicit_writing: bool,
}

impl NormalizedPrompt {
    pub fn parse(raw: &str) -> Self {
        let trimmed = raw.trim();
        let wants_json = crate::reflect::wants_json(trimmed);
        let without_json = if wants_json {
            crate::reflect::strip_json_directive(trimmed)
        } else {
            trimmed.to_string()
        };
        let lower = without_json.trim().to_ascii_lowercase();
        let explicit_writing = ["generate ", "write ", "draft "]
            .iter()
            .any(|prefix| lower.starts_with(prefix));
        let (requested_shape, requested_count) =
            match rheo_reason::form_document::parse_writing_goal(&without_json) {
                Some(goal) => (goal.shape, goal.count),
                None => (None, None),
            };
        let canonical = if !explicit_writing {
            rheo_reason::form_document::question_without_writing_shape(&without_json)
                .unwrap_or_else(|| without_json.trim().to_string())
        } else {
            without_json.trim().to_string()
        };
        Self {
            raw: trimmed.to_string(),
            canonical,
            requested_shape,
            requested_count,
            wants_json,
            explicit_writing,
        }
    }
}

/// Candidate surfaces considered by the whole-context router.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Surface {
    Writing,
    Codegen,
    Domain,
    Library,
    Discourse,
    Tool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceProposal {
    pub surface: Surface,
    pub score: i32,
    pub reason: String,
    pub active_forms: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct RouteContext {
    pub has_documents: bool,
    pub has_code_request: bool,
    pub has_domain_match: bool,
    pub has_library: bool,
    pub is_discourse_shaped: bool,
    pub active_forms: Vec<String>,
}

/// Score every eligible surface against the whole context and return the
/// winning proposal. A trailing-shape question (`What does X do in 3
/// paragraphs?`) with no matching domain finding routes to `Library` directly
/// instead of attempting `Writing` and failing.
pub fn select_surface(prompt: &NormalizedPrompt, ctx: &RouteContext) -> SurfaceProposal {
    let mut proposals = Vec::new();
    let lower = prompt.canonical.to_ascii_lowercase();
    let is_question = lower.ends_with('?')
        || [
            "what ", "how ", "why ", "who ", "when ", "where ", "which ", "does ", "is ", "are ",
        ]
        .iter()
        .any(|prefix| lower.starts_with(prefix));

    if ctx.has_code_request {
        proposals.push(SurfaceProposal {
            surface: Surface::Codegen,
            score: 100,
            reason: "explicit_code_request".to_string(),
            active_forms: ctx.active_forms.clone(),
        });
    }
    if ctx.has_documents && ctx.is_discourse_shaped {
        proposals.push(SurfaceProposal {
            surface: Surface::Discourse,
            score: 90,
            reason: "attached_discourse_shape".to_string(),
            active_forms: ctx.active_forms.clone(),
        });
    }
    if prompt.requested_shape.is_some() {
        let (score, reason) = if prompt.explicit_writing {
            (95, "explicit_writing_cue")
        } else if ctx.has_domain_match {
            (85, "question_shape_with_domain_match")
        } else {
            (10, "question_shape_without_domain_match")
        };
        proposals.push(SurfaceProposal {
            surface: Surface::Writing,
            score,
            reason: reason.to_string(),
            active_forms: ctx.active_forms.clone(),
        });
    }
    if ctx.has_domain_match {
        proposals.push(SurfaceProposal {
            surface: Surface::Domain,
            score: if is_question { 80 } else { 60 },
            reason: "active_domain_match".to_string(),
            active_forms: ctx.active_forms.clone(),
        });
    }
    if ctx.has_library {
        proposals.push(SurfaceProposal {
            surface: Surface::Library,
            score: if is_question { 75 } else { 50 },
            reason: "library_question".to_string(),
            active_forms: ctx.active_forms.clone(),
        });
    }
    proposals.push(SurfaceProposal {
        surface: Surface::Tool,
        score: 20,
        reason: "fallback_tool".to_string(),
        active_forms: ctx.active_forms.clone(),
    });
    proposals.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.surface.cmp(&right.surface))
    });
    proposals.into_iter().next().expect("fallback proposal")
}

// ---- "Inclinate" question-act fit gate (§15.12) ----------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MechanismGap {
    pub subject: String,
    pub reason: String,
    pub next: String,
}

/// Extract the subject `X` from a function/mechanism question such as
/// `What does a kidney do?` or `How does a carburetor work?`.
pub fn mechanism_subject(question: &str) -> Option<String> {
    let prompt = NormalizedPrompt::parse(question);
    let cleaned = prompt
        .canonical
        .trim()
        .trim_end_matches(['?', '.', '!'])
        .trim()
        .to_ascii_lowercase();
    let subject = if let Some(rest) = cleaned.strip_prefix("what does ") {
        rest.strip_suffix(" do")?
    } else if let Some(rest) = cleaned.strip_prefix("how does ") {
        rest.strip_suffix(" work")?
    } else {
        let rest = cleaned.strip_prefix("what do ")?;
        rest.strip_suffix(" do")?
    };
    let subject = subject
        .trim()
        .trim_start_matches("the ")
        .trim_start_matches("a ")
        .trim_start_matches("an ")
        .trim();
    (!subject.is_empty()).then(|| subject.to_string())
}

const MECHANISM_VERBS: &[&str] = &[
    "filter",
    "filters",
    "excrete",
    "excretes",
    "remove",
    "removes",
    "regulate",
    "regulates",
    "produce",
    "produces",
    "secrete",
    "secretes",
    "convert",
    "converts",
    "pump",
    "pumps",
    "store",
    "stores",
    "transport",
    "transports",
    "processes",
    "transform",
    "transforms",
    "control",
    "controls",
    "balance",
    "balances",
    "maintain",
    "maintains",
    "protect",
    "protects",
    "generate",
    "generates",
    "transmit",
    "transmits",
    "detect",
    "detects",
    "absorb",
    "absorbs",
    "break down",
    "breaks down",
    "function is",
    "functions to",
    "responsible for",
    "used to",
    "used for",
    "works by",
    "causes",
    "enables",
    "cleans",
    "clears",
];

/// Extract the subject `X` from a definitional question such as `What is a
/// kidney?` or `What are closures?`.
pub fn definition_subject(question: &str) -> Option<String> {
    let prompt = NormalizedPrompt::parse(question);
    let cleaned = prompt
        .canonical
        .trim()
        .trim_end_matches(['?', '.', '!'])
        .trim()
        .to_ascii_lowercase();
    let subject = cleaned
        .strip_prefix("what is ")
        .or_else(|| cleaned.strip_prefix("what are "))?;
    let subject = subject
        .split('?')
        .next()
        .unwrap_or(subject)
        .trim()
        .trim_end_matches(['?', '.', '!'])
        .trim_start_matches("the ")
        .trim_start_matches("a ")
        .trim_start_matches("an ")
        .trim();
    (!subject.is_empty()).then(|| subject.to_string())
}

const DEFINITION_CUES: &[&str] = &[
    " is a ",
    " is an ",
    " is the ",
    " is ",
    " are ",
    " defined as ",
    " refers to ",
    " means ",
    " consists of ",
    "definition:",
];

/// Unified `"inclinate"` question-act fit gate across text, JSON, and CLI
/// surfaces. Covers mechanism (`what does X do`, `how does X work`) and
/// definition (`what is X`, `what are X`) questions.
pub fn check_question_answer_fit(question: &str, answer: &str) -> Result<(), MechanismGap> {
    if mechanism_subject(question).is_some() {
        return check_mechanism_fit(question, answer);
    }
    let Some(subject) = definition_subject(question) else {
        return Ok(());
    };
    let trimmed = answer.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("unknown:")
        || trimmed.starts_with("no:")
        || trimmed.starts_with("refused:")
    {
        return Ok(());
    }
    let witness_lines: Vec<&str> = trimmed
        .lines()
        .filter(|line| {
            let t = line.trim_start();
            t.starts_with("- ") || t.contains(" — ") || t.contains(" p")
        })
        .collect();
    let haystack = if witness_lines.is_empty() {
        vec![trimmed]
    } else {
        witness_lines
    };
    let has_definition = haystack.iter().any(|line| {
        let lower = line.to_ascii_lowercase();
        lower.contains(&subject)
            && (DEFINITION_CUES.iter().any(|cue| lower.contains(cue))
                || MECHANISM_VERBS.iter().any(|verb| lower.contains(verb)))
    });
    if has_definition {
        Ok(())
    } else {
        Err(MechanismGap {
            reason: format!(
                "missing_definition: retrieved passages mention `{subject}` without defining it"
            ),
            next: format!(
                "Provide a source defining `{subject}`, or ask for mentions of `{subject}`."
            ),
            subject,
        })
    }
}

/// Suspend emission when a mechanism/function question (`What does X do?`)
/// receives only incidental mentions (fiction, etymology, OCR fragments) with
/// no function/causal clause naming the subject.
pub fn check_mechanism_fit(question: &str, answer: &str) -> Result<(), MechanismGap> {
    let Some(subject) = mechanism_subject(question) else {
        return Ok(());
    };
    let trimmed = answer.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("unknown:")
        || trimmed.starts_with("no:")
        || trimmed.starts_with("refused:")
    {
        return Ok(());
    }
    let witness_lines: Vec<&str> = trimmed
        .lines()
        .filter(|line| {
            let t = line.trim_start();
            t.starts_with("- ") || t.contains(" — ") || t.contains(" p")
        })
        .collect();
    let haystack = if witness_lines.is_empty() {
        vec![trimmed]
    } else {
        witness_lines
    };
    let has_mechanism = haystack.iter().any(|line| {
        let lower = line.to_ascii_lowercase();
        lower.contains(&subject)
            && MECHANISM_VERBS
                .iter()
                .any(|verb| lower.contains(verb))
    });
    if has_mechanism {
        Ok(())
    } else {
        Err(MechanismGap {
            reason: format!(
                "missing_mechanism: retrieved passages mention `{subject}` without describing what it does"
            ),
            next: format!(
                "Provide a source describing the function of `{subject}`, or ask for mentions of `{subject}`."
            ),
            subject,
        })
    }
}

/// Bounded suspension reformulation (§15.12): convert a mechanism/function
/// question into one definition probe when the first pass returns only
/// incidental mentions. Returns `None` when no distinct reformulation exists.
pub fn rewrite_for_suspension(question: &str) -> Option<String> {
    let subject = mechanism_subject(question)?;
    Some(format!("What is {subject}?"))
}

// ---- Two-slit cross-source interference (§3.2, §15.11) ---------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterferenceClaim {
    pub source: String,
    pub span: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContradictionPair {
    pub left: InterferenceClaim,
    pub right: InterferenceClaim,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterferenceReport {
    /// Claims attested in both sources (constructive interference).
    pub constructive: Vec<(InterferenceClaim, InterferenceClaim)>,
    /// Opposite-polarity claims over the same core predicate (destructive).
    pub destructive: Vec<ContradictionPair>,
    /// Claims present only in the left source.
    pub left_only: Vec<InterferenceClaim>,
    /// Claims present only in the right source.
    pub right_only: Vec<InterferenceClaim>,
}

fn canonical_claim(text: &str) -> (bool, String) {
    let mut lower = text
        .trim()
        .trim_end_matches(['.', '!', '?'])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    let negated = if lower.contains(" is not ") {
        lower = lower.replace(" is not ", " is ");
        true
    } else if lower.contains(" does not ") {
        lower = lower.replace(" does not ", " does ");
        true
    } else if lower.contains(" cannot ") {
        lower = lower.replace(" cannot ", " can ");
        true
    } else {
        false
    };
    (negated, lower)
}

/// Project the interference pattern between two attested claim sets:
/// constructive agreements, destructive opposite-polarity contradictions, and
/// one-sided gaps.
pub fn project_interference(
    left: &[InterferenceClaim],
    right: &[InterferenceClaim],
) -> InterferenceReport {
    let mut report = InterferenceReport::default();
    let mut right_matched = vec![false; right.len()];
    for l in left {
        let (l_neg, l_core) = canonical_claim(&l.text);
        let mut matched = false;
        for (idx, r) in right.iter().enumerate() {
            let (r_neg, r_core) = canonical_claim(&r.text);
            if l_core.is_empty() || l_core != r_core {
                continue;
            }
            matched = true;
            right_matched[idx] = true;
            if l_neg == r_neg {
                report.constructive.push((l.clone(), r.clone()));
            } else {
                report.destructive.push(ContradictionPair {
                    left: l.clone(),
                    right: r.clone(),
                });
            }
        }
        if !matched {
            report.left_only.push(l.clone());
        }
    }
    for (idx, r) in right.iter().enumerate() {
        if !right_matched[idx] {
            report.right_only.push(r.clone());
        }
    }
    report
}

// ---- Non-commuting 1-shot operator chains (§15.7) --------------------------

/// Ordered transformation sequence where `A -> B != B -> A`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperatorChain {
    pub steps: Vec<String>,
    pub outcome: String,
}

impl OperatorChain {
    pub fn new(steps: impl IntoIterator<Item = impl Into<String>>, outcome: &str) -> Self {
        let steps: Vec<String> = steps
            .into_iter()
            .map(|step| step.into().trim().to_ascii_lowercase())
            .filter(|step| !step.is_empty())
            .collect();
        Self {
            steps,
            outcome: outcome.trim().to_ascii_lowercase(),
        }
    }

    pub fn key(&self) -> String {
        format!(
            "chain:{}",
            crate::learn::short_digest(&self.steps.join("->"))
        )
    }

    pub fn to_candidate(&self) -> BlindedCandidate {
        BlindedCandidate {
            kind: "operator_chain".to_string(),
            pattern: json!({
                "kind": "operator_chain",
                "steps": self.steps,
                "outcome": self.outcome,
            }),
            tags: BTreeSet::from(["operator_chain".to_string(), self.outcome.clone()]),
        }
    }
}

/// Record a 1-shot operator chain in the party's private store (immediately
/// reusable by that party on turn 2) and stage a blinded copy for `k >= 2`
/// shared promotion.
pub fn record_operator_chain(
    root: &Path,
    model_dir: &Path,
    party: &str,
    chain: &OperatorChain,
) -> Result<StageOutcome, String> {
    let store = PrivateStore::open(root, party)?;
    store.record(PrivateEpisode {
        id: chain.key(),
        party: party.to_string(),
        session: party.to_string(),
        act: "operator_chain".to_string(),
        raw_facts: vec![chain.steps.join(" -> ")],
        claims: Vec::new(),
        prompts: Vec::new(),
        paths: Vec::new(),
        symbols: Vec::new(),
        quotes: Vec::new(),
        proofs: Vec::new(),
        outcome: chain.outcome.clone(),
        structure: json!({
            "kind": "operator_chain",
            "steps": chain.steps,
            "outcome": chain.outcome,
        }),
    })?;
    privacy::stage_candidate(model_dir, party, &chain.to_candidate())
}

/// Recall 1-shot operator chains belonging exclusively to `party`.
pub fn recall_session_chains(root: &Path, party: &str) -> Result<Vec<OperatorChain>, String> {
    let store = PrivateStore::open(root, party)?;
    let mut out = Vec::new();
    for episode in store.load()? {
        if episode.act != "operator_chain" {
            continue;
        }
        let Some(steps) = episode
            .structure
            .get("steps")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
        else {
            continue;
        };
        if !steps.is_empty() {
            out.push(OperatorChain {
                steps,
                outcome: episode.outcome,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalized_prompt_strips_trailing_shape_and_json_directive() {
        let prompt = NormalizedPrompt::parse("What does a kidney do in 3 paragraphs? respond in json");
        assert_eq!(prompt.canonical, "What does a kidney do?");
        assert_eq!(prompt.requested_shape.as_deref(), Some("paragraph"));
        assert_eq!(prompt.requested_count, Some(3));
        assert!(prompt.wants_json);
        assert!(!prompt.explicit_writing);
    }

    #[test]
    fn whole_context_router_prefers_library_over_writing_without_domain_match() {
        let prompt = NormalizedPrompt::parse("What does a kidney do in 3 paragraphs?");
        let winner = select_surface(
            &prompt,
            &RouteContext {
                has_library: true,
                has_domain_match: false,
                ..Default::default()
            },
        );
        assert_eq!(winner.surface, Surface::Library, "{winner:?}");

        let with_domain = select_surface(
            &prompt,
            &RouteContext {
                has_library: true,
                has_domain_match: true,
                ..Default::default()
            },
        );
        assert_eq!(with_domain.surface, Surface::Writing, "{with_domain:?}");
    }

    #[test]
    fn definition_fit_gate_rejects_incidental_mentions_and_accepts_definitions() {
        let mention = "yes: 1 witness(es)\n  - Children of Dune p129 — He touched a place over his left kidney. [Observed]";
        let gap = check_question_answer_fit("What is a kidney?", mention)
            .expect_err("incidental mention must not satisfy definition");
        assert!(gap.reason.contains("missing_definition"), "{gap:?}");

        let def = "yes: 1 witness(es)\n  - Anatomy p12 — A kidney is an organ that filters blood. [Observed]";
        check_question_answer_fit("What is a kidney?", def).expect("definition must pass");
    }

    #[test]
    fn inclinate_gate_rejects_fiction_mentions_and_accepts_mechanism_clauses() {
        let dune_reply = "yes: 2 witness(es) (coverage 37/37)\n  - Children of Dune p129 — He touched a place over his left kidney. [Observed]\n  - Sacred Mushroom p14 — KALAM, kidney, and butterfly. [Observed]";
        let gap = check_mechanism_fit("What does a kidney do in 3 paragraphs?", dune_reply)
            .expect_err("incidental mentions must abstain");
        assert_eq!(gap.subject, "kidney");
        assert!(gap.reason.contains("missing_mechanism"), "{gap:?}");

        let noun_process =
            "yes: 1 witness(es)\n  - Stedman p684 — a progressive degenerative process in the kidneys. [Observed]";
        assert!(
            check_mechanism_fit("What does a kidney do?", noun_process).is_err(),
            "noun `process` must not satisfy mechanism verb"
        );

        let phys_reply = "yes: 1 witness(es)\n  - Physiology p42 — The kidney filters waste products from the blood and regulates fluid balance. [Observed]";
        check_mechanism_fit("What does a kidney do?", phys_reply)
            .expect("mechanism clause must pass");
    }

    #[test]
    fn suspension_rewrites_mechanism_question_to_definition_probe() {
        assert_eq!(
            rewrite_for_suspension("What does a kidney do in 3 paragraphs?"),
            Some("What is kidney?".to_string())
        );
        assert_eq!(rewrite_for_suspension("What is a kidney?"), None);
    }

    #[test]
    fn interference_projection_separates_agreement_contradiction_and_gaps() {
        let left = vec![
            InterferenceClaim {
                source: "spec.md".to_string(),
                span: "line:1".to_string(),
                text: "The cache is bounded.".to_string(),
            },
            InterferenceClaim {
                source: "spec.md".to_string(),
                span: "line:2".to_string(),
                text: "The gate is enabled.".to_string(),
            },
            InterferenceClaim {
                source: "spec.md".to_string(),
                span: "line:3".to_string(),
                text: "The salt is external.".to_string(),
            },
        ];
        let right = vec![
            InterferenceClaim {
                source: "code.rs".to_string(),
                span: "line:10".to_string(),
                text: "The cache is bounded.".to_string(),
            },
            InterferenceClaim {
                source: "code.rs".to_string(),
                span: "line:20".to_string(),
                text: "The gate is not enabled.".to_string(),
            },
            InterferenceClaim {
                source: "code.rs".to_string(),
                span: "line:30".to_string(),
                text: "The hash is deterministic.".to_string(),
            },
        ];
        let report = project_interference(&left, &right);
        assert_eq!(report.constructive.len(), 1);
        assert_eq!(report.destructive.len(), 1);
        assert_eq!(report.destructive[0].left.span, "line:2");
        assert_eq!(report.destructive[0].right.span, "line:20");
        assert_eq!(report.left_only.len(), 1);
        assert_eq!(report.right_only.len(), 1);
    }

    #[test]
    fn operator_chains_are_non_commuting_and_session_local_until_k2() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-op-chain-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let models = dir.join("models");
        std::fs::create_dir_all(&models).unwrap();
        let verify_then_heal = OperatorChain::new(["verify", "heal"], "verified");
        let heal_then_verify = OperatorChain::new(["heal", "verify"], "verified");
        assert_ne!(verify_then_heal.key(), heal_then_verify.key());

        let first = record_operator_chain(&dir, &models, "alice", &verify_then_heal).unwrap();
        assert!(matches!(first, StageOutcome::Staged));
        assert_eq!(recall_session_chains(&dir, "alice").unwrap().len(), 1);
        assert!(recall_session_chains(&dir, "bob").unwrap().is_empty());

        let second = record_operator_chain(&dir, &models, "bob", &verify_then_heal).unwrap();
        assert!(matches!(second, StageOutcome::Promoted(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
