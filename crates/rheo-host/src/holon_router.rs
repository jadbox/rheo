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

/// Fold apostrophes and smart quotes when matching a subject inside dictionary
/// or OCR witness lines (`kid'ney` matches `kidney`).
fn fold_fit_text(text: &str) -> String {
    text.to_ascii_lowercase()
        .chars()
        .filter(|ch| {
            !matches!(
                ch,
                '\'' | '"' | '\u{2018}' | '\u{2019}' | '\u{201c}' | '\u{201d}'
            )
        })
        .collect()
}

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
            t.starts_with("- ")
                || t.starts_with("definition:")
                || t.contains(" — ")
                || t.contains(" p")
        })
        .collect();
    let haystack = if witness_lines.is_empty() {
        vec![trimmed]
    } else {
        witness_lines
    };
    let folded_subject = fold_fit_text(&subject);
    let has_definition = haystack.iter().any(|line| {
        let lower = line.to_ascii_lowercase();
        let folded = fold_fit_text(&lower);
        folded.contains(&folded_subject)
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
    let folded_subject = fold_fit_text(&subject);
    let has_mechanism = haystack.iter().any(|line| {
        let lower = line.to_ascii_lowercase();
        let folded = fold_fit_text(&lower);
        folded.contains(&folded_subject) && MECHANISM_VERBS.iter().any(|verb| lower.contains(verb))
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

// ---- Parametric 1-shot causal rules (V16.2) --------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailureSignature {
    pub code: String,
    pub target: String,
    pub detail: String,
}

impl FailureSignature {
    pub fn new(code: &str, target: &str, detail: &str) -> Self {
        Self {
            code: code.trim().to_ascii_lowercase(),
            target: target.trim().to_string(),
            detail: detail.trim().to_string(),
        }
    }
}

/// Parametric 1-shot rule with typed holes (`?file`, `?sym`, `?subject`).
/// Generalizes one verified recovery so turn 2 fires on renamed inputs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CausalRule {
    pub code: String,
    pub action_kind: String,
    pub action_template: String,
    pub postcondition: String,
    pub hits: usize,
}

impl CausalRule {
    pub fn key(&self) -> String {
        format!(
            "rule:{}",
            crate::learn::short_digest(&format!(
                "{}|{}|{}|{}",
                self.code, self.action_kind, self.action_template, self.postcondition
            ))
        )
    }

    pub fn to_candidate(&self) -> BlindedCandidate {
        BlindedCandidate {
            kind: "causal_rule".to_string(),
            pattern: json!({
                "kind": "causal_rule",
                "code": self.code,
                "action_kind": self.action_kind,
                "action_template": self.action_template,
                "postcondition": self.postcondition,
            }),
            tags: BTreeSet::from(["causal_rule".to_string(), self.postcondition.clone()]),
        }
    }

    pub fn instantiate(&self, failure: &FailureSignature) -> Option<String> {
        if self.code != failure.code {
            return None;
        }
        let target = if failure.target.trim().is_empty() {
            return None;
        } else {
            failure.target.trim()
        };
        Some(
            self.action_template
                .replace("?file", target)
                .replace("?sym", target)
                .replace("?subject", target),
        )
    }
}

/// Compile one verified failure→fix episode into a parametric `CausalRule`.
/// Replaces concrete file paths, symbols, or subjects with typed holes.
pub fn compile_causal_rule(
    failure: &FailureSignature,
    action_kind: &str,
    action_arg: &str,
    postcondition: &str,
) -> CausalRule {
    let hole = if action_arg.contains('/')
        || action_arg.contains(".rs")
        || action_arg.contains(".wgsl")
        || action_arg.contains(".md")
        || failure.target.contains('/')
        || failure.target.ends_with(".rs")
        || failure.target.ends_with(".wgsl")
        || failure.target.ends_with(".md")
    {
        "?file"
    } else if failure.code.contains("mechanism") || failure.code.contains("definition") {
        "?subject"
    } else {
        "?sym"
    };
    let template = if !failure.target.is_empty() && action_arg.contains(&failure.target) {
        action_arg.replace(&failure.target, hole)
    } else {
        hole.to_string()
    };
    CausalRule {
        code: failure.code.clone(),
        action_kind: action_kind.trim().to_ascii_lowercase(),
        action_template: template,
        postcondition: postcondition.trim().to_ascii_lowercase(),
        hits: 1,
    }
}

pub fn match_causal_rule(
    failure: &FailureSignature,
    rules: &[CausalRule],
) -> Option<(CausalRule, String)> {
    rules
        .iter()
        .find_map(|rule| rule.instantiate(failure).map(|arg| (rule.clone(), arg)))
}

/// Persist a 1-shot `CausalRule` in the party's private store immediately and
/// stage a blinded copy for `k >= 2` shared promotion.
pub fn record_causal_rule(
    root: &Path,
    model_dir: Option<&Path>,
    party: &str,
    rule: &CausalRule,
) -> Result<Option<StageOutcome>, String> {
    let store = PrivateStore::open(root, party)?;
    store.record(PrivateEpisode {
        id: rule.key(),
        party: party.to_string(),
        session: party.to_string(),
        act: "causal_rule".to_string(),
        raw_facts: vec![format!("{} -> {}", rule.code, rule.action_kind)],
        claims: Vec::new(),
        prompts: Vec::new(),
        paths: Vec::new(),
        symbols: Vec::new(),
        quotes: Vec::new(),
        proofs: Vec::new(),
        outcome: rule.postcondition.clone(),
        structure: serde_json::to_value(rule).unwrap_or(Value::Null),
    })?;
    if let Some(model_dir) = model_dir {
        Ok(Some(privacy::stage_candidate(
            model_dir,
            party,
            &rule.to_candidate(),
        )?))
    } else {
        Ok(None)
    }
}

pub fn recall_causal_rules(root: &Path, party: &str) -> Result<Vec<CausalRule>, String> {
    let store = PrivateStore::open(root, party)?;
    let mut out = Vec::new();
    for episode in store.load()? {
        if episode.act != "causal_rule" {
            continue;
        }
        if let Ok(rule) = serde_json::from_value::<CausalRule>(episode.structure) {
            out.push(rule);
        }
    }
    Ok(out)
}

// ---- Live cross-source comparison (V16.3) ----------------------------------

pub fn extract_claims(source: &str, text: &str) -> Vec<InterferenceClaim> {
    let mut claims = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim().trim_start_matches(['-', '*']).trim();
        if trimmed.len() < 8
            || trimmed.starts_with('#')
            || trimmed.starts_with("```")
            || trimmed.starts_with('|')
        {
            continue;
        }
        let span = format!("line:{}", idx + 1);
        for part in trimmed.split(['.', ';']) {
            let sentence = part.trim();
            if sentence.len() < 8 {
                continue;
            }
            claims.push(InterferenceClaim {
                source: source.to_string(),
                span: span.clone(),
                text: sentence.to_string(),
            });
        }
    }
    claims
}

/// Shared text rendering for two-slit cross-source interference reports.
pub fn render_interference(report: &InterferenceReport) -> String {
    let mut lines = Vec::new();
    for (left, right) in &report.constructive {
        lines.push(format!(
            "constructive: {} ({}:{}) == {} ({}:{})",
            left.text, left.source, left.span, right.text, right.source, right.span
        ));
    }
    for pair in &report.destructive {
        lines.push(format!(
            "destructive: {} ({}:{}) vs {} ({}:{})",
            pair.left.text,
            pair.left.source,
            pair.left.span,
            pair.right.text,
            pair.right.source,
            pair.right.span
        ));
    }
    for gap in &report.left_only {
        lines.push(format!(
            "left_only: {} ({}:{})",
            gap.text, gap.source, gap.span
        ));
    }
    for gap in &report.right_only {
        lines.push(format!(
            "right_only: {} ({}:{})",
            gap.text, gap.source, gap.span
        ));
    }
    lines.join("\n")
}

/// Extract a structured `FailureSignature` from tool refusal text so MCP,
/// `run_task`, and `rheo-serve` share one self-heal classification path.
pub fn extract_failure_signature(canonical: &str, text: &str) -> Option<FailureSignature> {
    let lower = text.to_ascii_lowercase();
    let code = if lower.contains("missing_mechanism") {
        "missing_mechanism"
    } else if lower.contains("missing_definition") {
        "missing_definition"
    } else if lower.contains("snapshot_files") || lower.contains("unresolved import") {
        "missing_snapshot_files"
    } else if lower.contains("e0425") {
        "e0425"
    } else if lower.contains("ambiguous") || lower.contains("multiple matches") {
        "ambiguous_match"
    } else {
        return None;
    };
    let target = text
        .split('`')
        .nth(1)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| canonical.to_string());
    let detail = text.lines().next().unwrap_or(text).trim().to_string();
    Some(FailureSignature::new(code, &target, &detail))
}

pub fn compare_sources(
    left_source: &str,
    left_text: &str,
    right_source: &str,
    right_text: &str,
) -> InterferenceReport {
    let left = extract_claims(left_source, left_text);
    let right = extract_claims(right_source, right_text);
    project_interference(&left, &right)
}

// ---- 1-step CEGIS self-heal planner (V16.4) --------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHealProposal {
    pub action_kind: String,
    pub argument: String,
    pub rationale: String,
    pub rule_key: Option<String>,
}

/// Propose one concrete recovery action for a structured failure. Recalled
/// 1-shot `CausalRule`s take precedence over built-in recovery heuristics.
pub fn plan_self_heal(
    failure: &FailureSignature,
    recalled_rules: &[CausalRule],
) -> Option<SelfHealProposal> {
    if let Some((rule, arg)) = match_causal_rule(failure, recalled_rules) {
        return Some(SelfHealProposal {
            action_kind: rule.action_kind.clone(),
            argument: arg,
            rationale: format!("recalled 1-shot rule for `{}`", failure.code),
            rule_key: Some(rule.key()),
        });
    }
    match failure.code.as_str() {
        "missing_snapshot_files" | "e0425" => Some(SelfHealProposal {
            action_kind: "snapshot_files".to_string(),
            argument: failure.target.clone(),
            rationale: "overlay missing dirty sibling file into gate worktree".to_string(),
            rule_key: None,
        }),
        "ambiguous_match" => Some(SelfHealProposal {
            action_kind: "symbol_scope".to_string(),
            argument: failure.target.clone(),
            rationale: "scope old_string inside its enclosing symbol".to_string(),
            rule_key: None,
        }),
        "missing_mechanism" => rewrite_for_suspension(&format!("What does {} do?", failure.target))
            .map(|reframed| SelfHealProposal {
                action_kind: "reframe_query".to_string(),
                argument: reframed,
                rationale: "reframe mechanism question into definition probe".to_string(),
                rule_key: None,
            }),
        "missing_definition" => Some(SelfHealProposal {
            action_kind: "request_source".to_string(),
            argument: failure.target.clone(),
            rationale: "no defining source is attested; suspend and request one".to_string(),
            rule_key: None,
        }),
        _ => None,
    }
}

// ---- Re-read-gated doc generation (V16.5) ----------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundedSpan {
    pub slot: String,
    pub source: String,
    pub span: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundedDocReport {
    pub markdown: String,
    pub filled_slots: Vec<String>,
    pub unfilled_slots: Vec<String>,
    pub dropped_contradictions: Vec<ContradictionPair>,
    pub dropped_unspanned: usize,
    pub unspanned_claims: usize,
}

/// Closed-loop doc generator: outline -> ground (attested spans only) ->
/// audit via `project_interference` -> revise (drop contradicting claims).
pub fn generate_grounded_doc(
    title: &str,
    outline: &[&str],
    spans: &[GroundedSpan],
    reference_claims: &[InterferenceClaim],
) -> GroundedDocReport {
    let mut lines = vec![format!("# {title}")];
    let mut filled_slots = Vec::new();
    let mut unfilled_slots = Vec::new();
    let mut dropped_contradictions = Vec::new();
    let mut dropped_unspanned = 0usize;
    for slot in outline {
        let mut accepted = Vec::new();
        for span in spans.iter().filter(|item| item.slot == *slot) {
            if span.source.trim().is_empty()
                || span.span.trim().is_empty()
                || span.text.trim().is_empty()
            {
                dropped_unspanned += 1;
                continue;
            }
            let claim = InterferenceClaim {
                source: span.source.clone(),
                span: span.span.clone(),
                text: span.text.clone(),
            };
            let report = project_interference(&[claim], reference_claims);
            if !report.destructive.is_empty() {
                dropped_contradictions.extend(report.destructive);
                continue;
            }
            accepted.push(span);
        }
        if accepted.is_empty() {
            unfilled_slots.push((*slot).to_string());
            continue;
        }
        filled_slots.push((*slot).to_string());
        lines.push(String::new());
        lines.push(format!("## {}", title_case(slot)));
        for span in accepted {
            lines.push(format!(
                "- {} ({}:{})",
                span.text.trim(),
                span.source,
                span.span
            ));
        }
    }
    if !unfilled_slots.is_empty() {
        lines.push(String::new());
        lines.push("## Unknown / Unfilled".to_string());
        for slot in &unfilled_slots {
            lines.push(format!("- `{slot}`: no attested span available"));
        }
    }
    GroundedDocReport {
        markdown: format!("{}\n", lines.join("\n")),
        filled_slots,
        unfilled_slots,
        dropped_contradictions,
        dropped_unspanned,
        unspanned_claims: 0,
    }
}

fn title_case(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

// ---- Task-outline parser & executor (V16.6) --------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskItem {
    pub id: String,
    pub status: String,
    pub title: String,
    pub body: String,
    pub falsifier: Option<String>,
    pub line: usize,
}

/// Parse `- [ ] **ID — Title.** ... Falsifier: ...` items from markdown text.
pub fn parse_tasks_md(text: &str) -> Vec<TaskItem> {
    let mut items = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut index = 0usize;
    while index < lines.len() {
        let trimmed = lines[index].trim_start();
        let (status, rest) = if let Some(rest) = trimmed.strip_prefix("- `[ ]` ") {
            ("open", rest)
        } else if let Some(rest) = trimmed.strip_prefix("- `[~]` ") {
            ("partial", rest)
        } else if let Some(rest) = trimmed.strip_prefix("- `[x]` ") {
            ("done", rest)
        } else if let Some(rest) = trimmed.strip_prefix("- [ ] ") {
            ("open", rest)
        } else if let Some(rest) = trimmed.strip_prefix("- [~] ") {
            ("partial", rest)
        } else if let Some(rest) = trimmed.strip_prefix("- [x] ") {
            ("done", rest)
        } else {
            index += 1;
            continue;
        };
        let mut block = rest.to_string();
        let start_line = index + 1;
        index += 1;
        while index < lines.len() {
            let next = lines[index];
            let next_trim = next.trim_start();
            if next_trim.is_empty() || next_trim.starts_with("- ") || next_trim.starts_with("## ") {
                break;
            }
            block.push(' ');
            block.push_str(next_trim);
            index += 1;
        }
        let header = block
            .strip_prefix("**")
            .and_then(|s| s.split_once("**"))
            .map(|(head, tail)| (head.trim(), tail.trim()))
            .unwrap_or(("", block.trim()));
        let (id, title) = header
            .0
            .split_once(" — ")
            .or_else(|| header.0.split_once(" - "))
            .map(|(id, title)| {
                (
                    id.trim().to_string(),
                    title.trim().trim_end_matches('.').to_string(),
                )
            })
            .unwrap_or_else(|| (format!("task_{start_line}"), header.0.to_string()));
        let body = header.1.to_string();
        let falsifier = body
            .split_once("Falsifier:")
            .map(|(_, check)| check.trim().trim_end_matches('.').to_string())
            .or_else(|| {
                body.split_once("Falsifiers:")
                    .map(|(_, check)| check.trim().trim_end_matches('.').to_string())
            });
        items.push(TaskItem {
            id,
            status: status.to_string(),
            title,
            body,
            falsifier,
            line: start_line,
        });
    }
    items
}

/// Update one task checkbox marker (`[ ]`, `[~]`, or `[x]`) by `id` in place.
pub fn update_task_marker(path: &Path, id: &str, marker: char) -> Result<bool, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let needle = format!("**{id} ");
    let mut changed = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.contains(&needle)
            && (line.trim_start().starts_with("- `[ ]`")
                || line.trim_start().starts_with("- `[~]`")
                || line.trim_start().starts_with("- `[x]`")
                || line.trim_start().starts_with("- [ ]")
                || line.trim_start().starts_with("- [~]")
                || line.trim_start().starts_with("- [x]"))
        {
            let updated = line
                .replacen("- `[ ]`", &format!("- `[{marker}]`"), 1)
                .replacen("- `[~]`", &format!("- `[{marker}]`"), 1)
                .replacen("- `[x]`", &format!("- `[{marker}]`"), 1)
                .replacen("- [ ]", &format!("- [{marker}]"), 1)
                .replacen("- [~]", &format!("- [{marker}]"), 1)
                .replacen("- [x]", &format!("- [{marker}]"), 1);
            changed = updated != line;
            out.push(updated);
        } else {
            out.push(line.to_string());
        }
    }
    if changed {
        std::fs::write(path, format!("{}\n", out.join("\n")))
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(changed)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskRunReport {
    pub id: String,
    pub status: String,
    pub action: Option<String>,
    pub command: Option<String>,
    pub witness: String,
    pub self_heal: Option<SelfHealProposal>,
    pub updated_file: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskAction {
    Compare {
        left: String,
        right: String,
    },
    Check {
        path: String,
    },
    Replace {
        path: String,
        old: String,
        new: String,
    },
    Distill {
        code: String,
        target: String,
        action: String,
        arg: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskBatchReport {
    pub passed: usize,
    pub failed: usize,
    pub previewed: usize,
    pub stopped_at: Option<String>,
    pub digest: String,
    pub reports: Vec<TaskRunReport>,
}

fn parse_quoted_arrow(spec: &str) -> Option<(String, String, String)> {
    let (path, rest) = spec.split_once('"')?;
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let (old, after_old) = rest.split_once('"')?;
    let (_, after_arrow) = after_old.split_once("->")?;
    let (_, after_new_quote) = after_arrow.split_once('"')?;
    let (new, _) = after_new_quote.split_once('"')?;
    Some((path.to_string(), old.to_string(), new.to_string()))
}

fn parse_kv_pairs(text: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for segment in text.split([',', ';']) {
        let segment = segment.trim();
        let eq_count = segment.matches('=').count();
        if eq_count == 1 {
            if let Some((k, v)) = segment.split_once('=') {
                pairs.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
            }
        } else if eq_count > 1 {
            for word in segment.split_whitespace() {
                if let Some((k, v)) = word.split_once('=') {
                    pairs.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
                }
            }
        }
    }
    pairs
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskIntent {
    Replace {
        path: String,
        old: String,
        new: String,
    },
    Compare {
        left: String,
        right: String,
    },
    Check {
        path: String,
    },
    RecallRules,
    Learn {
        path: String,
    },
    SolveQueue {
        path: String,
        all: bool,
        id: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnDirReport {
    pub target: String,
    pub files_scanned: usize,
    pub forms_enfolded: usize,
    pub latent: usize,
    pub active: usize,
    pub quiescent: usize,
    pub digest: String,
}

/// Language-neutral receiver access mode (Bohm & Hiley: implicate semantic
/// form prior to language-specific syntax like `&self` vs `this` vs `(d *Db)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiverAccess {
    #[default]
    None,
    Shared,
    Exclusive,
}

/// Language-neutral parameter access mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamAccess {
    #[default]
    Immutable,
    Mutable,
}

/// Language-neutral return effect shape.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum ReturnEffect {
    #[default]
    Value,
    Optional {
        inner: String,
    },
    Fallible {
        ok: String,
        err: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedSignature {
    pub language: String,
    pub file: String,
    pub symbol: String,
    pub receiver: Option<String>,
    #[serde(default)]
    pub receiver_access: ReceiverAccess,
    pub params: Vec<(String, String)>,
    #[serde(default)]
    pub param_access: Vec<ParamAccess>,
    pub return_type: Option<String>,
    #[serde(default)]
    pub return_effect: ReturnEffect,
    pub is_async: bool,
    pub is_pub: bool,
    pub result_ok: Option<String>,
    pub result_err: Option<String>,
    pub option_inner: Option<String>,
}

fn split_top_level(input: &str, sep: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth_angle = 0i32;
    let mut depth_paren = 0i32;
    let mut depth_bracket = 0i32;
    let mut start = 0usize;
    for (idx, ch) in input.char_indices() {
        match ch {
            '<' => depth_angle += 1,
            '>' => depth_angle = (depth_angle - 1).max(0),
            '(' => depth_paren += 1,
            ')' => depth_paren = (depth_paren - 1).max(0),
            '[' => depth_bracket += 1,
            ']' => depth_bracket = (depth_bracket - 1).max(0),
            c if c == sep && depth_angle == 0 && depth_paren == 0 && depth_bracket == 0 => {
                let piece = input[start..idx].trim();
                if !piece.is_empty() {
                    parts.push(piece.to_string());
                }
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }
    let tail = input[start..].trim();
    if !tail.is_empty() {
        parts.push(tail.to_string());
    }
    parts
}

fn unwrap_generic(ty: &str, wrapper: &str) -> Option<String> {
    let trimmed = ty.trim();
    let rest = trimmed.strip_prefix(&format!("{wrapper}<")).or_else(|| {
        trimmed
            .rsplit_once("::")
            .and_then(|(_, tail)| tail.strip_prefix(&format!("{wrapper}<")))
    })?;
    let inner = rest.strip_suffix('>')?;
    Some(inner.trim().to_string())
}

/// Extract referenced file path and method/function symbol from a task prompt
/// (e.g. `"add data caching to query method in SQL.rs"` -> `("SQL.rs", "query")`).
pub fn extract_task_file_and_symbol(task: &str) -> (Option<String>, Option<String>) {
    let mut file: Option<String> = None;
    for token in task.split_whitespace() {
        let clean = token.trim_matches(['`', '"', '\'', ',', ';', '.', '(', ')', ':']);
        if (clean.ends_with(".rs")
            || clean.ends_with(".ts")
            || clean.ends_with(".js")
            || clean.ends_with(".py")
            || clean.ends_with(".go")
            || clean.ends_with(".wgsl"))
            && !clean.is_empty()
        {
            file = Some(clean.to_string());
            break;
        }
    }
    let tokens: Vec<&str> = task.split_whitespace().collect();
    let mut symbol: Option<String> = None;
    for idx in 0..tokens.len() {
        let word = tokens[idx]
            .trim_matches(['`', '"', '\'', ',', ';', '.'])
            .to_ascii_lowercase();
        if matches!(word.as_str(), "method" | "function" | "fn") {
            if idx > 0 {
                let prev = tokens[idx - 1].trim_matches(['`', '"', '\'', ',', ';', '.', '(', ')']);
                if !prev.is_empty()
                    && !matches!(
                        prev.to_ascii_lowercase().as_str(),
                        "a" | "an" | "the" | "to" | "for" | "in" | "of" | "new" | "this"
                    )
                    && !prev.ends_with(".rs")
                {
                    symbol = Some(prev.to_string());
                    break;
                }
            }
            if idx + 1 < tokens.len() {
                let next = tokens[idx + 1].trim_matches(['`', '"', '\'', ',', ';', '.', '(', ')']);
                if !next.is_empty()
                    && !matches!(
                        next.to_ascii_lowercase().as_str(),
                        "in" | "from" | "of" | "to"
                    )
                    && !next.ends_with(".rs")
                {
                    symbol = Some(next.to_string());
                    break;
                }
            }
        }
    }
    // Fallback when the prompt is shorthand containing a code file path and no
    // explicit word "method"/"function" (e.g. `"load config loader.rs"`):
    // use a leading verb/noun before the file path as the target symbol cue.
    if symbol.is_none() && file.is_some() {
        for token in &tokens {
            let clean = token.trim_matches(['`', '"', '\'', ',', ';', '.', '(', ')', ':']);
            if clean.ends_with(".rs") || clean.ends_with(".ts") || clean.ends_with(".py") {
                continue;
            }
            let lower = clean.to_ascii_lowercase();
            if !matches!(
                lower.as_str(),
                "add"
                    | "a"
                    | "an"
                    | "the"
                    | "to"
                    | "for"
                    | "in"
                    | "with"
                    | "and"
                    | "using"
                    | "data"
                    | "config"
                    | "file"
                    | "new"
                    | "this"
            ) && clean.len() >= 3
            {
                symbol = Some(clean.trim_end_matches('s').to_string());
                break;
            }
        }
    }
    (file, symbol)
}

/// Parse a Rust function/method signature directly from source text, keeping
/// receiver, real parameter `(name, type)` pairs, return type, `async`/`pub`,
/// and unwrapped `Result<Ok, Err>` / `Option<T>`. Falls back to the first Rust
/// function in the file when an exact `fn <symbol>` is absent so shorthand
/// prompts (e.g. `"load config loader.rs"`) still bind a real signature.
pub fn parse_rust_signature(file: &str, source: &str, symbol: &str) -> Option<ObservedSignature> {
    let bare = symbol.rsplit("::").next().unwrap_or(symbol);
    let exact = format!("fn {bare}");
    if let Some(sig) = parse_rust_signature_with_needle(file, source, symbol, &exact) {
        return Some(sig);
    }
    parse_rust_signature_with_needle(file, source, symbol, "fn ")
}

fn parse_rust_signature_with_needle(
    file: &str,
    source: &str,
    symbol: &str,
    needle: &str,
) -> Option<ObservedSignature> {
    let mut header_start = None;
    for (line_idx, line) in source.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            continue;
        }
        if let Some(pos) = line.find(needle) {
            let after = line[pos + needle.len()..].chars().next().unwrap_or(' ');
            if needle == "fn " || after == '(' || after == '<' || after.is_whitespace() {
                header_start = Some(
                    source
                        .lines()
                        .take(line_idx)
                        .map(|l| l.len() + 1)
                        .sum::<usize>(),
                );
                break;
            }
        }
    }
    let start = header_start?;
    let tail = &source[start..];
    let body_idx = tail
        .find('{')
        .or_else(|| tail.find(';'))
        .unwrap_or(tail.len());
    let header = tail[..body_idx].replace('\n', " ");
    let fn_pos = header.find(needle)?;
    let prefix = header[..fn_pos].trim();
    let is_async = prefix.split_whitespace().any(|w| w == "async");
    let is_pub = prefix.split_whitespace().any(|w| w.starts_with("pub"));
    let after_fn_raw = &header[fn_pos + needle.len()..];
    let (extracted_name, after_fn) = if needle == "fn " {
        let trimmed = after_fn_raw.trim_start();
        let name: String = trimmed
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
            .collect();
        let rest = trimmed[name.len()..].trim_start();
        (name, rest)
    } else {
        (symbol.to_string(), after_fn_raw)
    };
    let paren_open = after_fn.find('(')?;
    let mut depth = 0i32;
    let mut paren_close = None;
    for (i, ch) in after_fn[paren_open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    paren_close = Some(paren_open + i);
                    break;
                }
            }
            _ => {}
        }
    }
    let paren_close = paren_close?;
    let raw_params = &after_fn[paren_open + 1..paren_close];
    let mut receiver = None;
    let mut params = Vec::new();
    for item in split_top_level(raw_params, ',') {
        let item = item.trim();
        if item == "self" || item == "&self" || item == "&mut self" || item.starts_with("mut self")
        {
            receiver = Some(item.to_string());
            continue;
        }
        if let Some((name, ty)) = item.split_once(':') {
            params.push((name.trim().to_string(), ty.trim().to_string()));
        }
    }
    let after_params = after_fn[paren_close + 1..].trim();
    let return_type = after_params
        .strip_prefix("->")
        .map(|rt| rt.split(" where ").next().unwrap_or(rt).trim().to_string());
    let (result_ok, result_err) = match return_type
        .as_deref()
        .and_then(|rt| unwrap_generic(rt, "Result"))
    {
        Some(inner) => {
            let parts = split_top_level(&inner, ',');
            if parts.len() == 2 {
                (Some(parts[0].clone()), Some(parts[1].clone()))
            } else {
                (Some(parts[0].clone()), None)
            }
        }
        None => (None, None),
    };
    let option_inner = return_type
        .as_deref()
        .and_then(|rt| unwrap_generic(rt, "Option"));
    // Project syntax -> language-neutral semantic roles (adapter boundary).
    let receiver_access = match receiver.as_deref() {
        Some("&self") => ReceiverAccess::Shared,
        Some("&mut self") | Some("self") | Some("mut self") => ReceiverAccess::Exclusive,
        Some(_) => ReceiverAccess::Shared,
        None => ReceiverAccess::None,
    };
    let param_access = params
        .iter()
        .map(|(_, ty)| {
            if ty.trim_start().starts_with("&mut ") {
                ParamAccess::Mutable
            } else {
                ParamAccess::Immutable
            }
        })
        .collect();
    let return_effect = if let Some(ref ok) = result_ok {
        ReturnEffect::Fallible {
            ok: ok.clone(),
            err: result_err.clone(),
        }
    } else if let Some(ref inner) = option_inner {
        ReturnEffect::Optional {
            inner: inner.clone(),
        }
    } else {
        ReturnEffect::Value
    };
    Some(ObservedSignature {
        language: "rust".to_string(),
        file: file.to_string(),
        symbol: extracted_name,
        receiver,
        receiver_access,
        params,
        param_access,
        return_type,
        return_effect,
        is_async,
        is_pub,
        result_ok,
        result_err,
        option_inner,
    })
}

/// Observe the real file/method signature from `root` when a task references
/// existing code (e.g. `"add data caching to query method in SQL.rs"`).
pub fn observe_task_signature(root: &Path, task: &str) -> Option<ObservedSignature> {
    let (file, symbol) = extract_task_file_and_symbol(task);
    let (file, symbol) = (file?, symbol?);
    let candidates = [root.join(&file), root.join("src").join(&file)];
    let full = candidates.into_iter().find(|p| p.is_file())?;
    let source = std::fs::read_to_string(&full).ok()?;
    let rel = full
        .strip_prefix(root)
        .map(|p| p.display().to_string())
        .unwrap_or(file);
    parse_rust_signature(&rel, &source, &symbol)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InferredTaskSpec {
    pub feature: String,
    pub target: String,
    pub source_basis: String,
    pub observed_signature: Option<ObservedSignature>,
    pub inputs: String,
    pub outputs: String,
    pub acceptance: String,
    pub tests: Vec<String>,
    pub matched_forms: Vec<String>,
    pub assumptions: Vec<String>,
    pub generate_code_prompt: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnsolvedTaskDiagnosis {
    pub reason_code: String,
    pub summary: String,
    pub suggested_next: String,
    pub task: String,
    pub missing: Vec<String>,
    pub matched_plans: Vec<MatchedCodePlan>,
    pub inferred_spec: Option<InferredTaskSpec>,
    pub field_summary: String,
}

const SKIP_LEARN_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".rheo",
    "models",
    "tmpagent",
    "tmpagents",
];
const MAX_LEARN_FILES: usize = 1024;
const MAX_LEARN_BYTES: u64 = 2 * 1024 * 1024;

fn walk_learn_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    if out.len() >= MAX_LEARN_FILES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if out.len() >= MAX_LEARN_FILES {
            return;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if SKIP_LEARN_DIRS.contains(&name) {
                continue;
            }
            walk_learn_files(&path, out);
        } else if path.is_file() {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if matches!(ext, "rs" | "md" | "txt")
                && std::fs::metadata(&path).is_ok_and(|meta| meta.len() <= MAX_LEARN_BYTES)
            {
                out.push(path);
            }
        }
    }
}

/// Scan a file or directory (respecting skipped dirs and bounded caps) and
/// enfold all extracted universal forms into `model_dir` at `k = 1`.
pub fn learn_directory(
    root: &Path,
    model_dir: &Path,
    party: &str,
    target: &str,
) -> Result<LearnDirReport, String> {
    let target_path = if Path::new(target).is_absolute() {
        std::path::PathBuf::from(target)
    } else {
        root.join(target)
    };
    if !target_path.exists() {
        return Err(format!(
            "learn: path does not exist: {}",
            target_path.display()
        ));
    }
    let mut files = Vec::new();
    if target_path.is_file() {
        files.push(target_path);
    } else {
        walk_learn_files(&target_path, &mut files);
    }
    let mut pool = privacy::load_staging(model_dir)?;
    let party_ref = privacy::blind_party(party);
    let safe_origin = privacy::safe_origin_label(&format!("session:{party}"));
    let mut dirty = false;
    let mut files_scanned = 0usize;
    let mut forms_enfolded = 0usize;
    let mut induced_forms = 0usize;
    for path in &files {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let kind = if ext == "rs" { "code" } else { "prose" };
        let (outcomes, changed) =
            enfold_into_pool(&mut pool, &party_ref, &safe_origin, kind, &text);
        dirty |= changed;
        if kind == "code" {
            let induced = crate::holon_induction::induce_code_forms_from_source(&text);
            if !induced.is_empty() {
                let added = crate::holon_induction::enfold_induced_into_pool(
                    &mut pool,
                    party,
                    &format!("session:{party}"),
                    induced,
                );
                if added > 0 {
                    dirty = true;
                    induced_forms += added;
                }
            }
        }
        files_scanned += 1;
        forms_enfolded += outcomes.len();
    }
    if dirty {
        privacy::save_staging(model_dir, &pool)?;
    }
    let (mut latent, mut active, mut quiescent) = (0usize, 0usize, 0usize);
    for mut rec in pool.records {
        rec.recompute_activity();
        match rec.activity {
            privacy::FormActivity::Latent => latent += 1,
            privacy::FormActivity::Active => active += 1,
            privacy::FormActivity::Quiescent => quiescent += 1,
        }
    }
    let digest = format!(
        "learned `{target}`: {files_scanned} file(s), {forms_enfolded} form observation(s), {induced_forms} newly induced skeleton(s) -> field: {latent} latent, {active} active, {quiescent} quiescent"
    );
    Ok(LearnDirReport {
        target: target.to_string(),
        files_scanned,
        forms_enfolded,
        latent,
        active,
        quiescent,
        digest,
    })
}

/// Return true when a prompt reads like an imperative prose coding task
/// (used to emit a structured gap diagnosis instead of falling through to
/// unrelated library search).
pub fn looks_like_coding_task(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    // Documentation requests over existing code (`write a short doc for ...`,
    // `document src/lib.rs`) belong to the prose/writing surface, not synthesis.
    if (lower.starts_with("write ")
        || lower.starts_with("document ")
        || lower.starts_with("describe ")
        || lower.starts_with("explain "))
        && (lower.contains("doc")
            || lower.contains("readme")
            || lower.contains("document")
            || lower.contains("explain")
            || lower.contains("describe"))
    {
        return false;
    }
    if [
        "build ",
        "implement ",
        "create ",
        "add a ",
        "write a ",
        "refactor ",
        "generate a ",
        "design a ",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
    {
        return true;
    }
    let has_ext = lower.contains(".rs")
        || lower.contains(".ts")
        || lower.contains(".js")
        || lower.contains(".py")
        || lower.contains(".go")
        || lower.contains(".wgsl");
    if has_ext
        && [
            "add ", "caching", "cache", "atomic", "persist", "retry", "validate", "loader", "load ",
        ]
        .iter()
        .any(|cue| lower.contains(cue))
    {
        return true;
    }
    lower.starts_with("add ")
        && [
            "method",
            "function",
            "caching",
            "cache",
            "retry",
            "validation",
        ]
        .iter()
        .any(|cue| lower.contains(cue))
}

/// Explain concretely why a prose task could not be solved logically right now:
/// observes existing code signatures first when named, then applies learned
/// `code_form` transducers so callers never have to re-specify attested types.
pub fn diagnose_unsolved_task(task: &str, model_dir: Option<&Path>) -> UnsolvedTaskDiagnosis {
    diagnose_unsolved_task_at(task, None, model_dir)
}

pub fn diagnose_unsolved_task_at(
    task: &str,
    root: Option<&Path>,
    model_dir: Option<&Path>,
) -> UnsolvedTaskDiagnosis {
    let lower = task.trim().to_ascii_lowercase();
    let mut missing = Vec::new();
    let has_path = task.contains(".rs")
        || task.contains(".md")
        || task.contains(".wgsl")
        || task.contains('/');
    if !has_path {
        missing.push("which file or module to write (e.g. `src/config.rs`)".to_string());
    }
    let has_contract = lower.contains("inputs:")
        || lower.contains("outputs:")
        || lower.contains("fn ")
        || lower.contains("returns ")
        || lower.contains("->");
    if !has_contract {
        missing.push(
            "inputs and return type (e.g. `Inputs: path: &Path`, `Outputs: Result<Config, String>`)"
                .to_string(),
        );
    }
    let has_falsifier = lower.contains("falsifier:")
        || lower.contains("test")
        || lower.contains("assert")
        || lower.contains("acceptance:");
    if !has_falsifier {
        missing.push(
            "how to verify it (e.g. `Acceptance: missing file returns default; write is atomic`)"
                .to_string(),
        );
    }
    let matched_plans = model_dir
        .map(|dir| match_code_forms(dir, task))
        .unwrap_or_default();
    let observed_sig = root.and_then(|dir| observe_task_signature(dir, task));
    let inferred_spec = infer_task_spec_from_plans_and_sig(task, &matched_plans, observed_sig);
    let has_concrete_op = lower.contains("replace ")
        || lower.contains("compare ")
        || lower.contains("check ")
        || lower.contains("solve ");
    let reason_code = if has_concrete_op || !matched_plans.is_empty() || inferred_spec.is_some() {
        "missing_knowledge".to_string()
    } else {
        missing.push("a learned pattern or example covering this task phrasing".to_string());
        "uninterpretable_task".to_string()
    };
    let clean_task = task.trim();
    let (summary, suggested_next) = if let Some(ref spec) = inferred_spec {
        let names = spec.matched_forms.join(", ");
        let summary = if spec.source_basis == "observed" {
            format!(
                "observed real signature in `{}` and derived a self-verified draft from [{names}] (review edge-case assumptions before writing)",
                spec.target
            )
        } else {
            format!(
                "inferred a complete self-verified draft from learned pattern(s) [{names}] (confirm inferred defaults before writing)"
            )
        };
        let suggested_next = format!(
            "call `generate_code` directly with the grounded spec (no placeholders):\n  generate_code {{\"prompt\": {:?}}}",
            spec.generate_code_prompt
        );
        (summary, suggested_next)
    } else {
        let count = missing.len();
        let summary = format!("no matching pattern yet; need {count} detail(s) to proceed");
        let suggested_next = format!(
            "teach Rheo from examples first (`ask \"train <dir>\"`), or call `generate_code` with:\n  generate_code {{\"prompt\": \"Feature: {clean_task}\\nTarget: src/<file>.rs\\nInputs: <args and types>\\nOutputs: <return type>\\nAcceptance: <verifiable check>\"}}"
        );
        (summary, suggested_next)
    };
    let field_summary = model_dir
        .and_then(|dir| privacy::field_counts(dir).ok())
        .map(|(l, a, q)| format!("learned field: {l} latent, {a} active, {q} quiescent (run `rheo model forms` to inspect)"))
        .unwrap_or_else(|| "learned field: empty".to_string());
    UnsolvedTaskDiagnosis {
        reason_code,
        summary,
        suggested_next,
        task: clean_task.to_string(),
        missing,
        matched_plans,
        inferred_spec,
        field_summary,
    }
}

/// Shared text format for session-local 1-shot `CausalRule`s plus the
/// enfolded universal field counts (`latent` / `active` / `quiescent`).
pub fn render_causal_rules(rules: &[CausalRule], party: &str) -> String {
    if rules.is_empty() {
        return format!("rules ({party}): 0");
    }
    rules
        .iter()
        .map(|rule| {
            format!(
                "{}: {} -> {}({}) [{}]",
                rule.key(),
                rule.code,
                rule.action_kind,
                rule.action_template,
                rule.postcondition
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

struct FormLaw {
    kind: &'static str,
    shape: &'static str,
    tag: &'static str,
    principle: &'static str,
    prose_all: &'static [&'static str],
    code_any: &'static [&'static str],
}

/// Declarative table of universal structural laws distilled from Rheo's
/// whitepaper and codebase. Every row is strictly delexicalized (zero raw
/// paths/symbols/quotes) and paired across prose and code channels so
/// `DocCodeMatch` activates `Latent -> Active` symmetrically.
const FORM_LAWS: &[FormLaw] = &[
    FormLaw {
        kind: "epistemic_law",
        shape: "abstain_without_evidence",
        tag: "soundness",
        principle: "when evidence is absent or contradictory, refuse with Unknown instead of guessing",
        prose_all: &["unknown", "refus"],
        code_any: &["return None", "let Some(", "Ok(None)"],
    },
    FormLaw {
        kind: "epistemic_law",
        shape: "form_not_magnitude",
        tag: "soundness",
        principle: "repeating a claim adds spans, never truth; a single contradiction overrides volume",
        prose_all: &["repetition", "truth"],
        code_any: &["BTreeSet", "dedup("],
    },
    FormLaw {
        kind: "epistemic_law",
        shape: "tier_separation",
        tag: "epistemic",
        principle: "keep Observed facts separate from Inferred conclusions and Hypothetical assumptions",
        prose_all: &["observed", "inferred"],
        code_any: &["Tier::", "FormActivity::"],
    },
    FormLaw {
        kind: "epistemic_law",
        shape: "identity_is_provenance",
        tag: "provenance",
        principle: "branch on schema, relation, interval, and provenance rather than entity names",
        prose_all: &["identity is provenance"],
        code_any: &["source_ref", "compute_id("],
    },
    FormLaw {
        kind: "epistemic_law",
        shape: "provenance_not_veracity",
        tag: "provenance",
        principle: "traceability records where a claim came from, not whether it is true",
        prose_all: &["provenance", "span"],
        code_any: &["provenance", "citation"],
    },
    FormLaw {
        kind: "epistemic_law",
        shape: "exact_syntactic_identity",
        tag: "precision",
        principle: "match names and claims by attested containment or exact syntax, not fuzzy similarity",
        prose_all: &["embedding", "never"],
        code_any: &["eq_ignore_ascii_case", "strip_prefix("],
    },
    FormLaw {
        kind: "verification_law",
        shape: "replay_over_trust",
        tag: "contract",
        principle: "verify certificates by replaying each step instead of trusting producer claims",
        prose_all: &["certificate", "replay"],
        code_any: &["verify_", "expect_hashes"],
    },
    FormLaw {
        kind: "code_contract",
        shape: "fail_closed_result",
        tag: "contract",
        principle: "surface failures explicitly via typed Result/Err rather than silent fallback",
        prose_all: &["named refusal"],
        code_any: &["-> Result<", "return Err("],
    },
    FormLaw {
        kind: "privacy_law",
        shape: "blind_boundary_membrane",
        tag: "privacy",
        principle: "separate private facts from shared forms at the boundary via typed holes and blind refs",
        prose_all: &["privacy"],
        code_any: &["blind_party", "hmac_sha256", "is_public_source"],
    },
    FormLaw {
        kind: "safety_law",
        shape: "preview_before_write",
        tag: "safety",
        principle: "default mutations to read-only preview; commit only under explicit write intent and gate",
        prose_all: &["preview", "write"],
        code_any: &["write: bool", "if !write"],
    },
    FormLaw {
        kind: "durability_law",
        shape: "atomic_or_revert",
        tag: "durability",
        principle: "stage writes atomically via temp file + rename or revert completely on failure",
        prose_all: &["rollback"],
        code_any: &[".tmp", "fs::rename("],
    },
    FormLaw {
        kind: "algebra_law",
        shape: "idempotent_projection",
        tag: "idempotence",
        principle: "queries and projections are idempotent observers that do not mutate the underlying complex",
        prose_all: &["idempotent"],
        code_any: &["read_only", "fn normalize("],
    },
    FormLaw {
        kind: "durability_law",
        shape: "append_only_ledger",
        tag: "ledger",
        principle: "derive views as projections of one append-only ledger instead of manually syncing stores",
        prose_all: &["append-only", "ledger"],
        code_any: &["append_", "LearningEvent::"],
    },
    FormLaw {
        kind: "algebra_law",
        shape: "non_commuting_order",
        tag: "order",
        principle: "preserve operation order when transformations do not commute (verify then heal != heal then verify)",
        prose_all: &["non-commut"],
        code_any: &["OperatorChain", "steps: Vec"],
    },
    FormLaw {
        kind: "compression_law",
        shape: "exact_compaction_witness",
        tag: "compaction",
        principle: "compact by removing only entailed/redundant distinctions while keeping every witness valid",
        prose_all: &["compaction", "witness"],
        code_any: &["compact_", "subsumption"],
    },
    FormLaw {
        kind: "verification_law",
        shape: "falsifier_per_claim",
        tag: "testing",
        principle: "every capability or change carries an explicit falsifier that fails when the invariant breaks",
        prose_all: &["falsifier"],
        code_any: &["#[test]", "assert_eq!"],
    },
    FormLaw {
        kind: "verification_law",
        shape: "mutant_killed_oracle",
        tag: "testing",
        principle: "a green test is only live when it fails on the reverted or mutated production body",
        prose_all: &["red-before"],
        code_any: &["red_before", "OracleVerdict::"],
    },
    FormLaw {
        kind: "performance_law",
        shape: "bounded_budget",
        tag: "bounds",
        principle: "enforce explicit caps on reads, matches, retries, and latency budgets instead of unbounded loops",
        prose_all: &["bound"],
        code_any: &["MAX_", "budget"],
    },
    FormLaw {
        kind: "temporal_law",
        shape: "state_change_not_contradiction",
        tag: "time",
        principle: "separate state change over time from logical contradiction using intervals or revisions",
        prose_all: &["interval"],
        code_any: &["as_of", "mtime_nanos"],
    },
    FormLaw {
        kind: "architecture_law",
        shape: "single_source_of_truth",
        tag: "simplicity",
        principle: "prefer one undivided representation and ledger over parallel subsystems joined by sync hooks",
        prose_all: &["sync hook"],
        code_any: &["pub use ", "canonical_name"],
    },
    FormLaw {
        kind: "architecture_law",
        shape: "thin_adapter_boundary",
        tag: "modularity",
        principle: "keep adapters strictly syntactic; place semantic laws in the shared language-neutral core",
        prose_all: &["adapter"],
        code_any: &["adapter_for", "source_kind"],
    },
    FormLaw {
        kind: "learning_law",
        shape: "counterexample_revocation",
        tag: "learning",
        principle: "treat learned forms as revocable hypotheses; a single verified counterexample quiets them",
        prose_all: &["feedback", "revis"],
        code_any: &["counterexamples", "quiet_form"],
    },
    FormLaw {
        kind: "normalization_law",
        shape: "canonical_normalization",
        tag: "precision",
        principle: "normalize layout, casing, and whitespace before matching or hashing so spelling noise never splits identity",
        prose_all: &["normalize"],
        code_any: &["to_ascii_lowercase", ".trim()"],
    },
    FormLaw {
        kind: "error_law",
        shape: "explicit_error_context",
        tag: "contract",
        principle: "wrap errors with path and operation context so every refusal tells the caller what failed and where",
        prose_all: &["diagnostic", "refusal"],
        code_any: &["map_err(", "format!(\"{}: {error}\""],
    },
    FormLaw {
        kind: "determinism_law",
        shape: "deterministic_ordering",
        tag: "determinism",
        principle: "use ordered maps/sets and explicit sorts so outputs and digests never depend on hash randomization",
        prose_all: &["deterministic", "order-independent"],
        code_any: &["BTreeMap", "sort_by("],
    },
    FormLaw {
        kind: "clarity_law",
        shape: "guard_early_return",
        tag: "simplicity",
        principle: "reject missing or invalid cases immediately with flat early returns rather than deep nested branches",
        prose_all: &["early", "refus"],
        code_any: &["else {", "continue;"],
    },
    FormLaw {
        kind: "caching_law",
        shape: "single_pass_cache",
        tag: "bounds",
        principle: "cache parsed metadata keyed by content stamp and discard safely; caches accelerate, never decide truth",
        prose_all: &["cache", "disposable"],
        code_any: &["file_cache", "mtime_nanos", "catalog_digest"],
    },
    FormLaw {
        kind: "termination_law",
        shape: "bounded_recursion",
        tag: "bounds",
        principle: "cap recursion depth, fuel, and scan size explicitly so every analysis terminates with a named refusal",
        prose_all: &["fuel cap"],
        code_any: &["MAX_", "depth("],
    },
    // Process & wholeness laws (Bohm & Hiley, universal across reasoning and software)
    FormLaw {
        kind: "process_law",
        shape: "active_information_guidance",
        tag: "active_info",
        principle: "a small structured form directs a much larger activity; form governs energy and magnitude",
        prose_all: &["active information"],
        code_any: &["active_forms", "plan_self_heal"],
    },
    FormLaw {
        kind: "process_law",
        shape: "inactive_latent_potential",
        tag: "learning",
        principle: "untriggered information stays enfolded as latent potential that can activate when contexts overlap",
        prose_all: &["active", "inactive", "information"],
        code_any: &["FormActivity::Latent", "Latent"],
    },
    FormLaw {
        kind: "process_law",
        shape: "implicate_explicate_projection",
        tag: "architecture",
        principle: "surface artifacts are explicate projections unfolded from one generative implicate whole",
        prose_all: &["implicate order", "explicate order"],
        code_any: &["projection", "unfold"],
    },
    FormLaw {
        kind: "process_law",
        shape: "holomovement_cycle",
        tag: "architecture",
        principle: "treat state and structure as one continuous cycle of enfoldment and unfoldment, not static isolated parts",
        prose_all: &["holomovement", "enfold"],
        code_any: &["enfold_source", "holomovement"],
    },
    FormLaw {
        kind: "process_law",
        shape: "whole_before_parts",
        tag: "context",
        principle: "resolve local ambiguity against the undivided whole context rather than isolated fragments",
        prose_all: &["undivided", "whole"],
        code_any: &["select_surface", "whole_context"],
    },
    FormLaw {
        kind: "process_law",
        shape: "interference_overlap",
        tag: "verification",
        principle: "when independent channels overlap, constructive agreement amplifies and destructive contradiction cancels",
        prose_all: &["interference", "overlap"],
        code_any: &["project_interference", "destructive"],
    },
    FormLaw {
        kind: "process_law",
        shape: "non_local_correlation",
        tag: "coupling",
        principle: "changes in one part of a coupled system constrain distant parts through shared context",
        prose_all: &["non-local", "whole"],
        code_any: &["cascade", "impact"],
    },
    FormLaw {
        kind: "process_law",
        shape: "super_implicate_order",
        tag: "hierarchy",
        principle: "higher-order forms organize lower rules, and verified lower outcomes revise higher orders",
        prose_all: &["super-implicate"],
        code_any: &["HigherOrder", "MAX_ORDER_LEVEL"],
    },
    FormLaw {
        kind: "process_law",
        shape: "recollection_from_whole",
        tag: "memory",
        principle: "recognize patterns and exceptions directly from the whole model rather than brute-force linear search",
        prose_all: &["re-collection"],
        code_any: &["recall_causal_rules", "match_code_forms"],
    },
    FormLaw {
        kind: "process_law",
        shape: "reflective_suspension",
        tag: "soundness",
        principle: "suspend reactive action to inspect whether a perceived match or threat is real or only a shadow",
        prose_all: &["reflection", "shadow"],
        code_any: &["rewrite_for_suspension", "check_question_answer_fit"],
    },
    FormLaw {
        kind: "process_law",
        shape: "relative_autonomy",
        tag: "modularity",
        principle: "stable subsystems are relatively autonomous abstractions, never fully independent of their background",
        prose_all: &["relatively", "autonomous"],
        code_any: &["pub mod ", "pub(crate) "],
    },
    FormLaw {
        kind: "process_law",
        shape: "contextual_meaning",
        tag: "context",
        principle: "meaning depends on the entire experimental or discourse context; isolating the observer alters the outcome",
        prose_all: &["entire experiment", "single"],
        code_any: &["RouteContext", "TurnScope"],
    },
    // Deeper reasoning & verification laws (whitepaper + engine)
    FormLaw {
        kind: "inference_law",
        shape: "abductive_boundary_probe",
        tag: "abduction",
        principle: "when deduction stalls, synthesize a minimal probe naming the missing premise without asserting it as fact",
        prose_all: &["abduction", "missing premise"],
        code_any: &["AbductiveProbe", "missing_premise"],
    },
    FormLaw {
        kind: "inference_law",
        shape: "anti_unification_lgg",
        tag: "learning",
        principle: "generalize distinct examples by keeping their exact shared structure and replacing differences with typed holes",
        prose_all: &["anti-unification"],
        code_any: &["lgg_json", "anti_unify"],
    },
    FormLaw {
        kind: "algebra_law",
        shape: "congruence_equivalence_class",
        tag: "equivalence",
        principle: "group equivalent realizations under a proof-producing quotient so rewrites preserve semantics",
        prose_all: &["e-graph", "congruence"],
        code_any: &["egraph", "canonicalize"],
    },
    FormLaw {
        kind: "compression_law",
        shape: "subsumption_pruning",
        tag: "compaction",
        principle: "eliminate derived redundancies while keeping the minimal generating basis intact",
        prose_all: &["smallest", "distinct"],
        code_any: &["subsumes", "compact_projections"],
    },
    FormLaw {
        kind: "verification_law",
        shape: "test_plan_isolation",
        tag: "testing",
        principle: "execute each verification case in an isolated directory with explicit matched/mismatch/refused verdicts",
        prose_all: &["isolated", "assertion"],
        code_any: &["temp_crate", "temp_dir()"],
    },
    FormLaw {
        kind: "safety_law",
        shape: "capability_preflight",
        tag: "safety",
        principle: "check required tools and capabilities before mutating state and refuse early if missing",
        prose_all: &["missing capabilities", "refuse before"],
        code_any: &["preflight", "which("],
    },
];

struct CodeFormTemplate {
    shape: &'static str,
    slots: &'static [&'static str],
    skeleton: &'static [&'static str],
    principle: &'static str,
    law_tags: &'static [&'static str],
    match_keywords: &'static [&'static str],
    prose_all: &'static [&'static str],
    code_all: &'static [&'static str],
    default_inputs: &'static str,
    default_outputs: &'static str,
    default_acceptance: &'static str,
    default_tests: &'static [&'static str],
}

/// Cross-language, reuse-worthy code forms (never raw snippets). Each row is
/// parameterized with typed holes, paired with governing `FORM_LAWS` tags, AND
/// carries its own default contract and self-verification checks so callers do
/// not have to hand-author boilerplate specs for familiar patterns.
const CODE_FORMS: &[CodeFormTemplate] = &[
    CodeFormTemplate {
        shape: "load_parse_validate_default",
        slots: &["?source", "?schema", "?default", "?err"],
        skeleton: &[
            "check ?source exists else return ?default",
            "read raw bytes from ?source",
            "parse bytes into ?schema",
            "validate version/invariants or return ?err",
        ],
        principle: "load optional structured state with explicit default-on-absent and schema version validation",
        law_tags: &["contract", "soundness"],
        match_keywords: &["load", "loader", "config", "state", "parse", "manifest"],
        prose_all: &["load", "schema"],
        code_all: &["exists()", "from_str"],
        default_inputs: "path: &Path",
        default_outputs: "Result<Value, String>",
        default_acceptance: "missing file returns default; valid file parses; malformed input returns Err",
        default_tests: &[
            "missing_source_returns_default",
            "valid_source_round_trips",
            "malformed_source_returns_err",
        ],
    },
    CodeFormTemplate {
        shape: "atomic_stage_commit",
        slots: &["?target", "?payload", "?tmp", "?err"],
        skeleton: &[
            "ensure parent directory exists",
            "serialize ?payload deterministically",
            "write full bytes to ?tmp",
            "atomically rename ?tmp -> ?target or return ?err",
        ],
        principle: "persist state atomically via temp file + rename so crashes never leave half-written files",
        law_tags: &["durability", "contract"],
        match_keywords: &["atomic", "write", "writer", "persist", "save", "store"],
        prose_all: &["temp", "rename"],
        code_all: &[".tmp", "rename("],
        default_inputs: "path: &Path, payload: &str",
        default_outputs: "Result<(), String>",
        default_acceptance: "write creates target with exact bytes; no leftover .tmp file; invalid target returns Err",
        default_tests: &[
            "atomic_write_persists_exact_bytes",
            "atomic_write_leaves_no_tmp_file",
            "atomic_write_overwrites_cleanly",
        ],
    },
    CodeFormTemplate {
        shape: "lookup_or_compute_cache",
        slots: &["?key", "?stamp", "?value", "?compute"],
        skeleton: &[
            "derive canonical (?key, ?stamp)",
            "return cached ?value on exact stamp hit",
            "run ?compute on miss",
            "store (?key, ?stamp, ?value) under bounded cap",
        ],
        principle: "cache expensive derivations keyed by content stamp; never treat a stale cache as truth",
        law_tags: &["bounds", "idempotence"],
        match_keywords: &[
            "cache", "caching", "memo", "index", "snapshot", "stamp", "query", "fetch",
        ],
        prose_all: &["cache", "stamp"],
        code_all: &["mtime", "cache"],
        default_inputs: "key: &str, stamp: u64",
        default_outputs: "Value",
        default_acceptance: "same (key, stamp) hits cache without recomputing; changed stamp invalidates",
        default_tests: &[
            "cache_hits_on_matching_stamp",
            "cache_invalidates_on_changed_stamp",
            "cache_respects_size_cap",
        ],
    },
    CodeFormTemplate {
        shape: "validate_transform_emit",
        slots: &["?input", "?output", "?err"],
        skeleton: &[
            "normalize ?input",
            "guard preconditions; return ?err early on invalid input",
            "apply pure deterministic transform",
            "emit typed ?output with provenance",
        ],
        principle: "structure pipelines as normalize -> guard -> pure transform -> typed output",
        law_tags: &["precision", "simplicity", "contract"],
        match_keywords: &[
            "transform",
            "convert",
            "pipeline",
            "normalize",
            "compile",
            "parser",
        ],
        prose_all: &["normalize", "transform"],
        code_all: &["trim()", "Result<"],
        default_inputs: "input: &str",
        default_outputs: "Result<String, String>",
        default_acceptance: "empty/invalid input returns Err; valid input transforms deterministically",
        default_tests: &[
            "rejects_invalid_input",
            "transform_is_deterministic",
            "normalizes_whitespace_and_case",
        ],
    },
    CodeFormTemplate {
        shape: "bounded_retry_loop",
        slots: &["?attempt", "?max_attempts", "?oracle", "?err"],
        skeleton: &[
            "initialize ?attempt = 0",
            "while ?attempt < ?max_attempts: propose candidate",
            "evaluate ?oracle; return candidate on pass",
            "increment ?attempt; return ?err when exhausted",
        ],
        principle: "bound iterative repair/retry loops explicitly and refuse with the last witness when exhausted",
        law_tags: &["bounds", "testing", "contract"],
        match_keywords: &["retry", "loop", "heal", "repair", "bounded", "iterate"],
        prose_all: &["bound", "loop"],
        code_all: &["while ", "Err("],
        default_inputs: "max_attempts: usize",
        default_outputs: "Result<String, String>",
        default_acceptance: "stops on first success; returns Err after exactly max_attempts failures",
        default_tests: &["stops_on_first_success", "fails_after_max_attempts"],
    },
    CodeFormTemplate {
        shape: "dispatch_table_router",
        slots: &["?raw_input", "?intent", "?handler", "?err"],
        skeleton: &[
            "normalize ?raw_input into canonical key",
            "classify into closed ?intent enum",
            "dispatch to owning ?handler",
            "return named refusal ?err for unmatched input",
        ],
        principle: "route commands/requests through one canonical classifier rather than ad-hoc fallback waterfalls",
        law_tags: &["simplicity", "modularity", "soundness"],
        match_keywords: &[
            "route", "router", "dispatch", "command", "cli", "handler", "endpoint",
        ],
        prose_all: &["canonical", "classifier"],
        code_all: &["match ", "None"],
        default_inputs: "raw: &str",
        default_outputs: "Option<Intent>",
        default_acceptance: "known commands route deterministically; unknown input returns None",
        default_tests: &["routes_known_command", "returns_none_for_unknown_input"],
    },
    CodeFormTemplate {
        shape: "batch_fail_fast_digest",
        slots: &["?items", "?step", "?digest"],
        skeleton: &[
            "filter to pending ?items",
            "for each item run ?step and record status",
            "stop on first failure with diagnostic/recovery hint",
            "emit compact 1-line-per-item ?digest",
        ],
        principle: "execute multi-step queues fail-fast and return a compact digest naming the exact stopping point",
        law_tags: &["bounds", "contract"],
        match_keywords: &["batch", "queue", "runner", "tasks", "digest", "workflow"],
        prose_all: &["batch", "fail"],
        code_all: &["for ", "break;"],
        default_inputs: "items: &[Item]",
        default_outputs: "BatchReport",
        default_acceptance: "stops on first failure leaving later items untouched and emits compact digest",
        default_tests: &[
            "runs_all_items_when_green",
            "stops_at_first_failure",
            "emits_compact_digest",
        ],
    },
    CodeFormTemplate {
        shape: "partition_diff_report",
        slots: &["?left", "?right", "?agree", "?conflict", "?gaps"],
        skeleton: &[
            "extract canonical keyed items from ?left and ?right",
            "pair identical keys as ?agree or polarity-inverted ?conflict",
            "collect unmatched items into ?gaps (left_only / right_only)",
            "return both sides' spans for every conflict",
        ],
        principle: "compare two sources by partitioning into agreements, two-span conflicts, and one-sided gaps",
        law_tags: &["provenance", "soundness"],
        match_keywords: &[
            "compare",
            "diff",
            "merge",
            "reconcile",
            "conflict",
            "contradiction",
        ],
        prose_all: &["contradiction", "span"],
        code_all: &["left_only", "right_only"],
        default_inputs: "left: &str, right: &str",
        default_outputs: "DiffReport",
        default_acceptance: "separates identical matches, opposite-polarity conflicts with both spans, and one-sided gaps",
        default_tests: &[
            "detects_agreements_conflicts_and_gaps",
            "cites_both_spans_for_conflicts",
        ],
    },
    CodeFormTemplate {
        shape: "delexicalize_and_stage",
        slots: &["?raw", "?holes", "?origin", "?pool"],
        skeleton: &[
            "replace concrete literals/paths in ?raw with typed ?holes",
            "attach privacy-safe ?origin (public key or blind hash)",
            "enfold into ?pool as Latent at k=1",
            "activate only on corroboration; quiet on counterexample",
        ],
        principle: "protect privacy at ingestion by delexicalizing into typed holes before storing in shared state",
        law_tags: &["privacy", "learning", "epistemic"],
        match_keywords: &[
            "privacy",
            "anonymize",
            "redact",
            "blind",
            "stage",
            "template",
            "learn",
        ],
        prose_all: &["privacy", "shape"],
        code_all: &["blind_party", "staging"],
        default_inputs: "raw: &str, origin: &str",
        default_outputs: "Result<FormActivity, String>",
        default_acceptance: "no raw identifier or private path enters shared output; starts Latent at k=1",
        default_tests: &[
            "strips_private_literals",
            "starts_latent_and_activates_on_corroboration",
        ],
    },
    CodeFormTemplate {
        shape: "preview_gate_commit",
        slots: &["?plan", "?write_flag", "?oracle", "?receipt"],
        skeleton: &[
            "compute deterministic ?plan / diff read-only",
            "if !?write_flag return preview ?plan without mutating",
            "verify ?oracle precondition against current snapshot",
            "commit atomically and emit ?receipt",
        ],
        principle: "separate planning from mutation: always preview first and commit only under an explicit flag and green gate",
        law_tags: &["safety", "durability", "contract"],
        match_keywords: &[
            "preview",
            "commit",
            "apply",
            "patch",
            "edit",
            "transaction",
            "gate",
            "update",
            "sync",
        ],
        prose_all: &["preview", "gate"],
        code_all: &["!write", "preview"],
        default_inputs: "plan: &Plan, write: bool",
        default_outputs: "Result<Receipt, String>",
        default_acceptance: "write=false performs zero mutations; write=true commits only when oracle passes",
        default_tests: &["preview_does_not_mutate", "commit_aborts_on_red_oracle"],
    },
    CodeFormTemplate {
        shape: "builder_validate_build",
        slots: &["?fields", "?invariants", "?value", "?err"],
        skeleton: &[
            "accumulate optional ?fields with safe defaults",
            "validate ?invariants before constructing ?value",
            "return typed ?err on missing or conflicting field",
            "return immutable validated ?value",
        ],
        principle: "separate configuration accumulation from invariant validation so invalid values cannot be constructed",
        law_tags: &["contract", "safety"],
        match_keywords: &["builder", "config", "options", "settings", "spec"],
        prose_all: &["builder", "validate"],
        code_all: &["Default", "pub fn build"],
        default_inputs: "options: Options",
        default_outputs: "Result<Value, String>",
        default_acceptance: "missing required fields return Err; valid options construct deterministically",
        default_tests: &["rejects_invalid_options", "builds_valid_value"],
    },
    CodeFormTemplate {
        shape: "graph_closure_fixpoint",
        slots: &["?seed", "?rules", "?fuel", "?closure"],
        skeleton: &[
            "seed ?closure with attested initial facts",
            "repeat up to ?fuel: derive new facts from ?rules",
            "stop when no new facts are added (fixpoint)",
            "return ?closure or named fuel-exhaustion refusal",
        ],
        principle: "compute transitive closure monotonically to fixpoint under an explicit fuel cap",
        law_tags: &["bounds", "determinism", "equivalence"],
        match_keywords: &[
            "closure",
            "fixpoint",
            "graph",
            "transitive",
            "reachability",
            "datalog",
        ],
        prose_all: &["closure", "fixpoint"],
        code_all: &["while ", "insert("],
        default_inputs: "seeds: &[Fact], max_steps: usize",
        default_outputs: "Result<Vec<Fact>, String>",
        default_acceptance: "terminates at fixpoint; order-independent; refuses cleanly if max_steps exceeded",
        default_tests: &[
            "reaches_exact_fixpoint",
            "stops_on_fuel_cap",
            "is_order_independent",
        ],
    },
    CodeFormTemplate {
        shape: "scoped_guard_cleanup",
        slots: &["?resource", "?work", "?cleanup"],
        skeleton: &[
            "acquire temporary ?resource (dir, lock, cwd, worktree)",
            "execute ?work inside scope",
            "release/restore ?resource unconditionally on exit or error",
        ],
        principle: "tie temporary resources to lexical scope guards so errors never leak state or locks",
        law_tags: &["durability", "safety"],
        match_keywords: &["guard", "cleanup", "raii", "drop", "lock", "cwd", "tempdir"],
        prose_all: &["cleanup", "scope"],
        code_all: &["impl Drop for ", "fn drop("],
        default_inputs: "resource: Resource",
        default_outputs: "Result<(), String>",
        default_acceptance: "resource is released on both normal return and early error",
        default_tests: &["cleans_up_on_success", "cleans_up_on_early_error"],
    },
    CodeFormTemplate {
        shape: "recursive_tree_walk_bounded",
        slots: &["?root", "?skip_dirs", "?filter", "?max_files", "?files"],
        skeleton: &[
            "read directory entries and sort deterministically",
            "skip ignored ?skip_dirs and oversize files",
            "collect entries matching ?filter up to ?max_files",
            "return sorted ?files with truncation indicator",
        ],
        principle: "walk directory trees deterministically with explicit skip lists and file/size caps",
        law_tags: &["bounds", "determinism"],
        match_keywords: &["walk", "scan", "traverse", "discover", "directory", "tree"],
        prose_all: &["skipped", "directory"],
        code_all: &["read_dir(", "is_dir()"],
        default_inputs: "root: &Path, max_files: usize",
        default_outputs: "Result<Vec<PathBuf>, String>",
        default_acceptance: "skips ignored dirs, sorts deterministically, and respects max_files cap",
        default_tests: &["skips_ignored_dirs", "respects_max_files_cap", "is_sorted"],
    },
    CodeFormTemplate {
        shape: "parse_ast_project_ir",
        slots: &["?source", "?ast", "?ir", "?spans", "?err"],
        skeleton: &[
            "parse ?source into syntax tree ?ast",
            "walk ?ast and lower nodes into normalized ?ir",
            "attach exact ?spans to every lowered node",
            "keep unparsed regions labelled or return ?err",
        ],
        principle: "keep language adapters thin: parse syntax into one shared span-preserving IR",
        law_tags: &["modularity", "provenance", "precision"],
        match_keywords: &["ast", "parser", "lower", "ir", "adapter", "syntax", "lexer"],
        prose_all: &["adapter", "syntax"],
        code_all: &["tree_sitter", "lower"],
        default_inputs: "source: &str",
        default_outputs: "Result<IrNode, String>",
        default_acceptance: "valid syntax lowers with spans; invalid input returns named Err without panicking",
        default_tests: &["lowers_valid_source_with_spans", "refuses_invalid_syntax"],
    },
    CodeFormTemplate {
        shape: "diff_patch_apply_rollback",
        slots: &["?target", "?patch", "?backup", "?oracle", "?err"],
        skeleton: &[
            "verify before-hash of ?target matches ?patch",
            "snapshot ?backup before-image",
            "apply ?patch and run ?oracle",
            "restore ?backup byte-for-byte if ?oracle fails",
        ],
        principle: "make mutations reversible: verify hash, snapshot before-image, apply, rollback on red oracle",
        law_tags: &["durability", "safety", "testing"],
        match_keywords: &["rollback", "undo", "backup", "restore", "patch", "migrate"],
        prose_all: &["rollback", "snapshot"],
        code_all: &["before_hash", "restore"],
        default_inputs: "target: &Path, patch: &Patch",
        default_outputs: "Result<Receipt, String>",
        default_acceptance: "green oracle keeps patch and emits receipt; red oracle restores exact before bytes",
        default_tests: &["commits_on_green_oracle", "restores_exact_bytes_on_red"],
    },
    CodeFormTemplate {
        shape: "cli_flag_parse_validate",
        slots: &["?argv", "?opts", "?err"],
        skeleton: &[
            "iterate ?argv tokens in order",
            "parse known flags with required values into ?opts",
            "reject unknown flags or missing values with ?err",
            "return validated ?opts with safe defaults",
        ],
        principle: "parse CLI flags strictly into a typed options struct and reject unknown flags by name",
        law_tags: &["contract", "precision", "soundness"],
        match_keywords: &["flags", "argv", "args", "cli", "subcommand", "options"],
        prose_all: &["unknown flag"],
        code_all: &["args[", "--json"],
        default_inputs: "args: &[String]",
        default_outputs: "Result<Options, String>",
        default_acceptance: "valid flags populate typed options; unknown flag or missing value returns Err",
        default_tests: &[
            "parses_valid_flags",
            "rejects_unknown_flag",
            "rejects_missing_value",
        ],
    },
    CodeFormTemplate {
        shape: "http_json_envelope_handler",
        slots: &["?req", "?payload", "?resp", "?err"],
        skeleton: &[
            "validate HTTP method and parse JSON body into ?payload",
            "delegate to shared core domain handler",
            "wrap result or refusal in uniform status/reason/data envelope",
            "return typed HTTP status and JSON ?resp",
        ],
        principle: "keep HTTP endpoints thin wrappers returning one uniform JSON envelope over the shared core",
        law_tags: &["modularity", "contract", "simplicity"],
        match_keywords: &[
            "http", "endpoint", "api", "server", "webhook", "json", "request",
        ],
        prose_all: &["envelope", "endpoint"],
        code_all: &["/v1/", "serde_json::from_"],
        default_inputs: "req: &Request",
        default_outputs: "Reply",
        default_acceptance: "malformed JSON returns 4xx refusal envelope; valid request returns uniform JSON envelope",
        default_tests: &["rejects_malformed_json", "returns_uniform_envelope"],
    },
    CodeFormTemplate {
        shape: "stream_bounded_buffer",
        slots: &["?stream", "?cap", "?buf", "?truncated"],
        skeleton: &[
            "read chunks from ?stream into ?buf",
            "stop appending when byte or line count reaches ?cap",
            "set ?truncated flag and preserve explicit tail/marker",
            "return bounded ?buf without unbounded memory growth",
        ],
        principle: "bound streaming or file reads explicitly and mark truncation instead of risking OOM",
        law_tags: &["bounds", "durability"],
        match_keywords: &[
            "stream",
            "buffer",
            "truncate",
            "read_exact",
            "tail",
            "chunk",
        ],
        prose_all: &["truncate", "bound"],
        code_all: &["read_exact(", "take("],
        default_inputs: "input: &str, max_bytes: usize",
        default_outputs: "(String, bool)",
        default_acceptance: "inputs within cap pass unchanged; oversize inputs truncate cleanly with flag set",
        default_tests: &[
            "keeps_input_under_cap",
            "truncates_oversize_input_with_flag",
        ],
    },
    CodeFormTemplate {
        shape: "idempotent_upsert_merge",
        slots: &["?collection", "?item", "?key"],
        skeleton: &[
            "compute canonical ?key for ?item",
            "if ?key exists merge provenance/metadata without duplicating",
            "else insert ?item into ?collection",
            "keep ?collection canonically ordered",
        ],
        principle: "deduplicate by canonical identity and merge provenance so repeated ingestion is idempotent",
        law_tags: &["idempotence", "determinism", "provenance"],
        match_keywords: &[
            "upsert",
            "dedup",
            "merge",
            "insert",
            "idempotent",
            "registry",
        ],
        prose_all: &["idempotent", "merge"],
        code_all: &["entry(", "or_insert"],
        default_inputs: "item: Item",
        default_outputs: "bool",
        default_acceptance: "inserting an identical item twice yields one entry with merged provenance",
        default_tests: &["inserts_new_item", "merges_duplicate_idempotently"],
    },
];

fn infer_module_name(task: &str) -> String {
    const STOP: &[&str] = &[
        "build",
        "implement",
        "create",
        "add",
        "write",
        "refactor",
        "optimize",
        "generate",
        "design",
        "a",
        "an",
        "the",
        "for",
        "with",
        "that",
        "and",
        "or",
        "in",
        "to",
        "of",
        "atomic",
        "bounded",
        "simple",
        "new",
        "fast",
        "safe",
        "clean",
        "fail-fast",
    ];
    let words: Vec<String> = task
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty() && !STOP.contains(w))
        .take(2)
        .map(str::to_string)
        .collect();
    if words.is_empty() {
        "feature".to_string()
    } else {
        words.join("_")
    }
}

/// Infer a complete, zero-placeholder, self-verifying `generate_code` spec
/// from a plain prose request and its matched learned `code_form`s. When an
/// `ObservedSignature` is present from existing code, it takes strict
/// precedence over generic defaults (algebraic signature transducer).
pub fn infer_task_spec_from_plans(
    task: &str,
    plans: &[MatchedCodePlan],
) -> Option<InferredTaskSpec> {
    infer_task_spec_from_plans_and_sig(task, plans, None)
}

fn format_observed_inputs(sig: &ObservedSignature) -> String {
    let mut parts = Vec::new();
    if let Some(ref recv) = sig.receiver {
        parts.push(recv.clone());
    }
    for (name, ty) in &sig.params {
        parts.push(format!("{name}: {ty}"));
    }
    parts.join(", ")
}

pub fn infer_task_spec_from_plans_and_sig(
    task: &str,
    plans: &[MatchedCodePlan],
    observed: Option<ObservedSignature>,
) -> Option<InferredTaskSpec> {
    if plans.is_empty() && observed.is_none() {
        return None;
    }
    let clean = task.trim();
    if let Some(sig) = observed {
        let target = sig.file.clone();
        let mut inputs = format_observed_inputs(&sig);
        let outputs = sig.return_type.clone().unwrap_or_else(|| "()".to_string());
        let mut acceptance = Vec::new();
        let mut tests = Vec::new();
        let mut matched_forms = Vec::new();
        let mut assumptions = vec![format!(
            "Observed real signature: {}{}{}fn {}({}) -> {}",
            if sig.is_pub { "pub " } else { "" },
            if sig.is_async { "async " } else { "" },
            "",
            sig.symbol,
            inputs,
            outputs
        )];
        for plan in plans {
            matched_forms.push(plan.shape.clone());
            match plan.shape.as_str() {
                "lookup_or_compute_cache" => {
                    let key_names: Vec<&str> = sig.params.iter().map(|(n, _)| n.as_str()).collect();
                    let key_desc = if key_names.is_empty() {
                        "()".to_string()
                    } else {
                        format!("({})", key_names.join(", "))
                    };
                    // Language-neutral semantic checks over ReceiverAccess / ParamAccess / ReturnEffect.
                    if sig.receiver_access == ReceiverAccess::Shared {
                        assumptions.push(
                            "Shared/read-only receiver: caching requires mutable receiver access OR interior mutability (e.g. `Mutex`/`RwLock` in Rust, internal map field in TS/Go/Python)."
                                .to_string(),
                        );
                    }
                    for ((name, ty), access) in sig.params.iter().zip(&sig.param_access) {
                        if *access == ParamAccess::Mutable {
                            assumptions.push(format!(
                                "Parameter `{name}: {ty}` is mutable/exclusive and not directly keyable by value."
                            ));
                        }
                    }
                    match &sig.return_effect {
                        ReturnEffect::Fallible { ok, err } => {
                            let err_label = err.as_deref().unwrap_or("Err");
                            acceptance.push(format!(
                                "cache keyed by {key_desc} stores `Ok({ok})` only; transient `Err({err_label})` bypasses cache"
                            ));
                            tests.push("cache_hits_same_args_without_recomputing".to_string());
                            tests.push("cache_misses_on_distinct_args".to_string());
                            tests.push("cache_does_not_store_err".to_string());
                        }
                        ReturnEffect::Optional { inner } => {
                            acceptance.push(format!(
                                "cache keyed by {key_desc} returns optional `{inner}`; confirm whether absent/None values are cached"
                            ));
                            tests.push("cache_hits_same_args_without_recomputing".to_string());
                            tests.push("cache_misses_on_distinct_args".to_string());
                            tests.push("cache_handles_none_policy".to_string());
                        }
                        ReturnEffect::Value => {
                            acceptance.push(format!(
                                "cache keyed by {key_desc} returns `{outputs}` without recomputing on hit"
                            ));
                            tests.push("cache_hits_same_args_without_recomputing".to_string());
                            tests.push("cache_misses_on_distinct_args".to_string());
                        }
                    }
                    assumptions.push(
                        "Eviction defaults to a bounded cap (`MAX_CACHE_ENTRIES`) unless TTL/LRU is specified."
                            .to_string(),
                    );
                }
                "bounded_retry_loop" => {
                    if !inputs.contains("max_attempts") {
                        inputs = if inputs.is_empty() {
                            "max_attempts: usize".to_string()
                        } else {
                            format!("{inputs}, max_attempts: usize")
                        };
                    }
                    acceptance.push(
                        "retries up to max_attempts, returns first Ok, returns Err when exhausted"
                            .to_string(),
                    );
                    tests.push("stops_on_first_success".to_string());
                    tests.push("fails_after_max_attempts".to_string());
                }
                other => {
                    if let Some(spec) = CODE_FORMS.iter().find(|cf| cf.shape == other) {
                        acceptance.push(spec.default_acceptance.to_string());
                        for t in spec.default_tests {
                            tests.push((*t).to_string());
                        }
                    }
                }
            }
        }
        if acceptance.is_empty() {
            acceptance.push(format!("preserves signature `({inputs}) -> {outputs}`"));
            tests.push("preserves_observed_signature".to_string());
        }
        let acceptance_str = acceptance.join("; ");
        let generate_code_prompt = format!(
            "Feature: {clean}\nTarget: {target}\nInputs: {inputs}\nOutputs: {outputs}\nAcceptance: {acceptance_str}"
        );
        return Some(InferredTaskSpec {
            feature: clean.to_string(),
            target,
            source_basis: "observed".to_string(),
            observed_signature: Some(sig),
            inputs,
            outputs,
            acceptance: acceptance_str,
            tests,
            matched_forms,
            assumptions,
            generate_code_prompt,
        });
    }
    let module = infer_module_name(clean);
    let target = format!("src/{module}.rs");
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    let mut acceptance = Vec::new();
    let mut tests = Vec::new();
    let mut matched_forms = Vec::new();
    for plan in plans {
        let Some(spec) = CODE_FORMS.iter().find(|cf| cf.shape == plan.shape) else {
            continue;
        };
        matched_forms.push(plan.shape.clone());
        for part in spec.default_inputs.split(',').map(str::trim) {
            if !part.is_empty() && !inputs.iter().any(|existing: &String| existing == part) {
                inputs.push(part.to_string());
            }
        }
        if !outputs
            .iter()
            .any(|existing: &String| existing == spec.default_outputs)
        {
            outputs.push(spec.default_outputs.to_string());
        }
        if !acceptance
            .iter()
            .any(|existing: &String| existing == spec.default_acceptance)
        {
            acceptance.push(spec.default_acceptance.to_string());
        }
        for test in spec.default_tests {
            if !tests.iter().any(|existing: &String| existing == test) {
                tests.push((*test).to_string());
            }
        }
    }
    if matched_forms.is_empty() {
        return None;
    }
    let inputs_str = inputs.join(", ");
    let outputs_str = outputs
        .first()
        .cloned()
        .unwrap_or_else(|| "Result<(), String>".to_string());
    let acceptance_str = acceptance.join("; ");
    let assumptions = vec![
        format!("Target inferred from task noun: `{target}` (Inferred)"),
        format!(
            "Contract & self-verification checks inferred from learned form(s) [{}] (Inferred)",
            matched_forms.join(", ")
        ),
    ];
    let generate_code_prompt = format!(
        "Feature: {clean}\nTarget: {target}\nInputs: {inputs_str}\nOutputs: {outputs_str}\nAcceptance: {acceptance_str}"
    );
    Some(InferredTaskSpec {
        feature: clean.to_string(),
        target,
        source_basis: "inferred".to_string(),
        observed_signature: None,
        inputs: inputs_str,
        outputs: outputs_str,
        acceptance: acceptance_str,
        tests,
        matched_forms,
        assumptions,
        generate_code_prompt,
    })
}

/// A learned cross-language code form paired with the active universal laws
/// that govern implementing it for a task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchedCodePlan {
    pub shape: String,
    pub activity: String,
    pub slots: Vec<String>,
    pub skeleton: Vec<String>,
    pub principle: String,
    pub source_refs: Vec<String>,
    pub governing_laws: Vec<String>,
}

/// Dynamic, delexicalized structural-principle extractor for arbitrary unseen
/// prose books (history, medicine, law, science, philosophy). Captures only
/// abstract reasoning frame shapes — zero raw sentences, quotes, or names.
pub fn extract_prose_principles(text: &str) -> Vec<BlindedCandidate> {
    struct FrameCue {
        shape: &'static str,
        tag: &'static str,
        principle: &'static str,
        any: &'static [&'static str],
    }
    const FRAMES: &[FrameCue] = &[
        FrameCue {
            shape: "frame_conditional_norm",
            tag: "normative",
            principle: "distinguish conditional obligations (when/if X, must/should Y) from unconditional facts",
            any: &[
                "must only",
                "should always",
                "if and only if",
                "provided that",
            ],
        },
        FrameCue {
            shape: "frame_definition_schema",
            tag: "definition",
            principle: "anchor key terms via explicit definitional clauses (is defined as / refers to / consists of)",
            any: &["is defined as", "refers to", "consists of", "known as"],
        },
        FrameCue {
            shape: "frame_causal_mechanism",
            tag: "mechanism",
            principle: "represent causal relations explicitly (causes / produces / prevents / regulates)",
            any: &[
                "causes ",
                "produces ",
                "prevents ",
                "regulates ",
                "leads to ",
            ],
        },
        FrameCue {
            shape: "frame_contrastive_distinction",
            tag: "contrast",
            principle: "preserve explicit contrasts (rather than / instead of / in contrast to) so alternatives do not merge",
            any: &[
                "rather than ",
                "instead of ",
                "in contrast to ",
                "not merely ",
            ],
        },
        FrameCue {
            shape: "frame_bound_invariant",
            tag: "bounds",
            principle: "record explicit quantitative bounds (at least / at most / no more than) as invariants",
            any: &["at least ", "at most ", "no more than ", "bounded by "],
        },
        FrameCue {
            shape: "frame_exception_boundary",
            tag: "boundary",
            principle: "preserve exception clauses (except when / unless / does not apply) alongside general rules",
            any: &["except when ", "unless ", "does not apply", "only when "],
        },
    ];
    let lower = text.to_ascii_lowercase();
    let mut out = Vec::new();
    for frame in FRAMES {
        let hits = frame.any.iter().filter(|cue| lower.contains(*cue)).count();
        if hits > 0 {
            out.push(BlindedCandidate {
                kind: "book_principle".to_string(),
                pattern: json!({
                    "shape": frame.shape,
                    "principle": frame.principle,
                    "source_kind": "prose",
                }),
                tags: BTreeSet::from([frame.tag.to_string(), frame.shape.to_string()]),
            });
        }
    }
    out
}

/// Extract strictly delexicalized universal forms, cross-language code forms,
/// and dynamic prose principle frames at `k = 1` (zero raw paths/quotes).
pub fn extract_structural_forms(source_kind: &str, text: &str) -> Vec<BlindedCandidate> {
    let lower = text.to_ascii_lowercase();
    let mut forms = Vec::new();
    for law in FORM_LAWS {
        let matched = if source_kind == "prose" {
            law.prose_all.iter().all(|cue| lower.contains(cue))
        } else if source_kind == "code" {
            law.code_any.iter().any(|cue| text.contains(cue))
        } else {
            false
        };
        if matched {
            forms.push(BlindedCandidate {
                kind: law.kind.to_string(),
                pattern: json!({
                    "shape": law.shape,
                    "principle": law.principle,
                    "source_kind": source_kind,
                }),
                tags: BTreeSet::from([law.tag.to_string(), law.shape.to_string()]),
            });
        }
    }
    for cf in CODE_FORMS {
        let matched = if source_kind == "prose" {
            cf.prose_all.iter().all(|cue| lower.contains(cue))
        } else if source_kind == "code" {
            cf.code_all.iter().all(|cue| text.contains(cue))
        } else {
            false
        };
        if matched {
            let mut tags: BTreeSet<String> = cf.law_tags.iter().map(|t| (*t).to_string()).collect();
            tags.insert(cf.shape.to_string());
            tags.insert("code_form".to_string());
            forms.push(BlindedCandidate {
                kind: "code_form".to_string(),
                pattern: json!({
                    "shape": cf.shape,
                    "slots": cf.slots,
                    "skeleton": cf.skeleton,
                    "principle": cf.principle,
                    "source_kind": source_kind,
                }),
                tags,
            });
        }
    }
    if source_kind == "prose" {
        forms.extend(extract_prose_principles(text));
    }
    forms
}

/// Pure in-memory enfoldment step into an already-loaded `StagingPool`.
/// Returns `(outcomes, dirty)` so batch callers (`learn_directory`, `rheo train`)
/// perform exactly ONE load + ONE atomic save instead of O(files * forms) I/O.
pub fn enfold_into_pool(
    pool: &mut privacy::StagingPool,
    party_ref: &str,
    safe_origin: &str,
    source_kind: &str,
    text: &str,
) -> (Vec<(String, privacy::FormActivity)>, bool) {
    let extracted = extract_structural_forms(source_kind, text);
    let mut outcomes = Vec::with_capacity(extracted.len());
    let mut dirty = false;
    for candidate in extracted {
        let shape = candidate
            .pattern
            .get("shape")
            .and_then(Value::as_str)
            .unwrap_or(&candidate.kind)
            .to_string();
        let mut opposite_channel_match = false;
        for rec in &mut pool.records {
            let other_kind = rec
                .candidate
                .pattern
                .get("source_kind")
                .and_then(Value::as_str);
            let same_shape = rec.candidate.pattern.get("shape") == candidate.pattern.get("shape");
            if other_kind.is_some_and(|k| k != source_kind)
                && (same_shape || !rec.candidate.tags.is_disjoint(&candidate.tags))
            {
                opposite_channel_match = true;
                if rec
                    .channels
                    .insert(privacy::CorroborationChannel::DocCodeMatch)
                {
                    dirty = true;
                }
                rec.recompute_activity();
            }
        }
        let channel = opposite_channel_match.then_some(privacy::CorroborationChannel::DocCodeMatch);
        if let Some(existing) = pool
            .records
            .iter_mut()
            .find(|rec| rec.candidate == candidate)
        {
            if existing.parties.insert(party_ref.to_string()) {
                dirty = true;
            }
            if existing.source_refs.insert(safe_origin.to_string()) {
                dirty = true;
            }
            if let Some(ch) = channel
                && existing.channels.insert(ch)
            {
                dirty = true;
            }
            let prev = existing.activity;
            existing.recompute_activity();
            if existing.activity != prev {
                dirty = true;
            }
            outcomes.push((shape, existing.activity));
        } else {
            let mut channels = BTreeSet::new();
            if let Some(ch) = channel {
                channels.insert(ch);
            }
            let mut record = privacy::StagingRecord {
                candidate,
                parties: BTreeSet::from([party_ref.to_string()]),
                activity: privacy::FormActivity::Latent,
                channels,
                counterexamples: Vec::new(),
                source_refs: BTreeSet::from([safe_origin.to_string()]),
            };
            record.recompute_activity();
            let activity = record.activity;
            pool.records.push(record);
            dirty = true;
            outcomes.push((shape, activity));
        }
    }
    (outcomes, dirty)
}

/// One unified folding entry point shared by `read`, `ask "train ./"`, and
/// `rheo train library`. Loads once and writes once (only when changed).
pub fn enfold_source(
    model_dir: &Path,
    party: &str,
    origin: &str,
    source_kind: &str,
    text: &str,
) -> Result<Vec<(String, privacy::FormActivity)>, String> {
    let mut pool = privacy::load_staging(model_dir)?;
    let party_ref = privacy::blind_party(party);
    let safe_origin = privacy::safe_origin_label(origin);
    let (outcomes, dirty) =
        enfold_into_pool(&mut pool, &party_ref, &safe_origin, source_kind, text);
    if dirty {
        privacy::save_staging(model_dir, &pool)?;
    }
    Ok(outcomes)
}

/// Compatibility wrapper delegating directly to the unified `enfold_source`.
pub fn enfold_from_content(
    model_dir: &Path,
    party: &str,
    source_kind: &str,
    text: &str,
) -> Result<Vec<(String, privacy::FormActivity)>, String> {
    enfold_source(
        model_dir,
        party,
        &format!("session:{party}"),
        source_kind,
        text,
    )
}

/// Match an imperative code task against learned cross-language `code_form`
/// templates AND pair each match with the active universal `FORM_LAWS` whose
/// tags overlap, so templates and laws work hand-in-hand during synthesis.
pub fn match_code_forms(model_dir: &Path, task: &str) -> Vec<MatchedCodePlan> {
    let lower = task.to_ascii_lowercase();
    let Ok(pool) = privacy::load_staging(model_dir) else {
        return Vec::new();
    };
    let mut active_laws: BTreeSet<(String, String)> = BTreeSet::new();
    let mut seen_shapes: BTreeSet<String> = BTreeSet::new();
    let mut plans: Vec<MatchedCodePlan> = Vec::new();

    for mut rec in pool.records.clone() {
        rec.recompute_activity();
        if rec.candidate.kind != "code_form"
            && rec.activity == privacy::FormActivity::Active
            && let (Some(shape), Some(principle)) = (
                rec.candidate.pattern.get("shape").and_then(Value::as_str),
                rec.candidate
                    .pattern
                    .get("principle")
                    .and_then(Value::as_str),
            )
        {
            for tag in &rec.candidate.tags {
                if tag != shape {
                    active_laws.insert((tag.clone(), format!("{shape}: {principle}")));
                }
            }
        }
    }

    for mut rec in pool.records {
        rec.recompute_activity();
        if rec.candidate.kind != "code_form" || rec.activity == privacy::FormActivity::Quiescent {
            continue;
        }
        let Some(shape) = rec.candidate.pattern.get("shape").and_then(Value::as_str) else {
            continue;
        };
        if seen_shapes.contains(shape) {
            continue;
        }
        let Some(spec) = CODE_FORMS.iter().find(|cf| cf.shape == shape) else {
            continue;
        };
        if !spec.match_keywords.iter().any(|kw| lower.contains(kw)) {
            continue;
        }
        seen_shapes.insert(shape.to_string());
        let mut governing_laws: Vec<String> = active_laws
            .iter()
            .filter(|(tag, _)| spec.law_tags.contains(&tag.as_str()))
            .map(|(_, line)| line.clone())
            .collect();
        governing_laws.sort();
        governing_laws.dedup();
        plans.push(MatchedCodePlan {
            shape: shape.to_string(),
            activity: format!("{:?}", rec.activity).to_ascii_lowercase(),
            slots: spec.slots.iter().map(|s| (*s).to_string()).collect(),
            skeleton: spec.skeleton.iter().map(|s| (*s).to_string()).collect(),
            principle: spec.principle.to_string(),
            source_refs: rec.source_refs.into_iter().collect(),
            governing_laws,
        });
    }
    plans
}

/// Compact human-readable and JSON report for `rheo model forms`, grouped by
/// universal laws vs cross-language `code_form` templates, with provenance.
pub fn forms_report_json(model_dir: &Path) -> Value {
    let _ = crate::holon_ledger::replay_if_missing(model_dir);
    let Ok(pool) = privacy::load_staging(model_dir) else {
        return json!({"status": "ok", "latent": 0, "active": 0, "quiescent": 0, "forms": [], "templates": [], "induced": []});
    };
    let (mut latent, mut active, mut quiescent) = (0usize, 0usize, 0usize);
    let mut forms = Vec::new();
    let mut templates = Vec::new();
    let mut induced = Vec::new();
    for mut rec in pool.records {
        rec.recompute_activity();
        let activity = match rec.activity {
            privacy::FormActivity::Latent => {
                latent += 1;
                "latent"
            }
            privacy::FormActivity::Active => {
                active += 1;
                "active"
            }
            privacy::FormActivity::Quiescent => {
                quiescent += 1;
                "quiescent"
            }
        };
        let shape = rec
            .candidate
            .pattern
            .get("shape")
            .and_then(Value::as_str)
            .unwrap_or(&rec.candidate.kind);
        let entry = json!({
            "activity": activity,
            "kind": rec.candidate.kind,
            "shape": shape,
            "principle": rec.candidate.pattern.get("principle"),
            "slots": rec.candidate.pattern.get("slots"),
            "skeleton": rec.candidate.pattern.get("skeleton"),
            "channels": rec.channels,
            "from": rec.source_refs,
            "counterexamples": rec.counterexamples,
        });
        if rec.candidate.kind == "code_form" {
            templates.push(entry);
        } else if rec.candidate.kind == "induced_code_form" {
            induced.push(entry);
        } else {
            forms.push(entry);
        }
    }
    json!({
        "status": "ok",
        "latent": latent,
        "active": active,
        "quiescent": quiescent,
        "forms": forms,
        "templates": templates,
        "induced": induced,
    })
}

pub fn render_forms_report(model_dir: &Path) -> String {
    let report = forms_report_json(model_dir);
    let latent = report["latent"].as_u64().unwrap_or(0);
    let active = report["active"].as_u64().unwrap_or(0);
    let quiescent = report["quiescent"].as_u64().unwrap_or(0);
    let mut lines = vec![format!(
        "model forms: {latent} latent, {active} active, {quiescent} quiescent"
    )];
    let mut push_group = |title: &str, items: Option<&Vec<Value>>| {
        let Some(items) = items else {
            return;
        };
        if items.is_empty() {
            return;
        }
        lines.push(format!("\n{title}:"));
        let mut seen = BTreeSet::new();
        for item in items {
            let act = item["activity"].as_str().unwrap_or("latent");
            let kind = item["kind"].as_str().unwrap_or("form");
            let shape = item["shape"].as_str().unwrap_or("?");
            let key = format!("{act}|{kind}|{shape}");
            if !seen.insert(key) {
                continue;
            }
            let from: Vec<&str> = item["from"]
                .as_array()
                .map(|arr| arr.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let origin = if from.is_empty() {
                "origin: legacy".to_string()
            } else {
                format!("from: {}", from.join(", "))
            };
            let principle = item["principle"].as_str().unwrap_or("");
            lines.push(format!(
                "  [{act}] {kind}: {shape} — {principle} ({origin})"
            ));
            if let Some(skel) = item["skeleton"].as_array() {
                let steps: Vec<&str> = skel.iter().filter_map(Value::as_str).collect();
                lines.push(format!("    steps: {}", steps.join(" -> ")));
            }
            if let Some(cex) = item["counterexamples"].as_array()
                && !cex.is_empty()
            {
                let cs: Vec<&str> = cex.iter().filter_map(Value::as_str).collect();
                lines.push(format!("    counterexamples: {}", cs.join(", ")));
            }
        }
    };
    push_group(
        "Cross-language code forms (templates)",
        report["templates"].as_array(),
    );
    push_group(
        "Induced code forms (discovered via AST-LGG)",
        report["induced"].as_array(),
    );
    push_group("Universal laws", report["forms"].as_array());
    lines.join("\n")
}

/// Render a compact summary of the shared enfolded field (`latent`, `active`,
/// `quiescent` counts plus active universal principles).
pub fn render_field_summary(model_dir: &Path) -> String {
    let _ = crate::holon_ledger::replay_if_missing(model_dir);
    let Ok(mut pool) = privacy::load_staging(model_dir) else {
        return String::new();
    };
    // Enfold any external runtime seed laws (`models/seed-forms.json`) as Latent.
    if let Ok(catalog) = crate::holon_induction::load_seed_catalog(Some(model_dir)) {
        let mut dirty = false;
        for law in catalog.laws {
            let candidate = BlindedCandidate {
                kind: law.kind,
                pattern: json!({
                    "shape": law.shape,
                    "principle": law.principle,
                    "source_kind": "seed",
                }),
                tags: BTreeSet::from([law.tag, law.shape]),
            };
            if let Some(existing) = pool
                .records
                .iter_mut()
                .find(|rec| rec.candidate == candidate)
            {
                if existing
                    .source_refs
                    .insert("library:seed-forms.json".to_string())
                {
                    dirty = true;
                }
            } else {
                let mut rec = privacy::StagingRecord {
                    candidate,
                    parties: BTreeSet::from([privacy::blind_party("seed")]),
                    activity: privacy::FormActivity::Latent,
                    channels: BTreeSet::new(),
                    counterexamples: Vec::new(),
                    source_refs: BTreeSet::from(["library:seed-forms.json".to_string()]),
                };
                rec.recompute_activity();
                pool.records.push(rec);
                dirty = true;
            }
        }
        if dirty {
            let _ = privacy::save_staging(model_dir, &pool);
        }
    }
    let (mut latent, mut active, mut quiescent, mut induced) = (0usize, 0usize, 0usize, 0usize);
    let mut active_principles = BTreeSet::new();
    for mut rec in pool.records {
        rec.recompute_activity();
        if rec.candidate.kind == "induced_code_form" {
            induced += 1;
        }
        match rec.activity {
            privacy::FormActivity::Latent => latent += 1,
            privacy::FormActivity::Active => {
                active += 1;
                if let (Some(shape), Some(principle)) = (
                    rec.candidate.pattern.get("shape").and_then(Value::as_str),
                    rec.candidate
                        .pattern
                        .get("principle")
                        .and_then(Value::as_str),
                ) {
                    active_principles.insert(format!("  - [active] {shape}: {principle}"));
                }
            }
            privacy::FormActivity::Quiescent => quiescent += 1,
        }
    }
    let header = if induced > 0 {
        format!(
            "field: {latent} latent, {active} active, {quiescent} quiescent ({induced} induced)"
        )
    } else {
        format!("field: {latent} latent, {active} active, {quiescent} quiescent")
    };
    let mut lines = vec![header];
    lines.extend(active_principles);
    lines.join("\n")
}

fn parse_natural_replace(raw: &str) -> Option<(String, String, String)> {
    // Form A: `replace <path> "<old>" -> "<new>"`
    if let Some(res) = parse_quoted_arrow(raw) {
        return Some(res);
    }
    // Form B: `replace "<old>" with "<new>" in <path>`
    let (_, after_q1) = raw.split_once('"')?;
    let (old, after_old) = after_q1.split_once('"')?;
    let lower_after = after_old.to_ascii_lowercase();
    let with_idx = lower_after.find("with")?;
    let after_with = &after_old[with_idx + 4..];
    let (_, after_q2) = after_with.split_once('"')?;
    let (new, after_new) = after_q2.split_once('"')?;
    let lower_tail = after_new.to_ascii_lowercase();
    let in_idx = lower_tail.find(" in ")?;
    let path = after_new[in_idx + 4..]
        .trim()
        .trim_end_matches(['.', ',', ';'])
        .trim_matches('`')
        .split_whitespace()
        .next()?;
    if path.is_empty() {
        return None;
    }
    Some((path.to_string(), old.to_string(), new.to_string()))
}

/// One shared intent classifier for `ask`, `rheo-serve`, and plain-prose
/// `tasks.md` items. Never guesses on ambiguous text (`None`).
pub fn classify_task_intent(text: &str, source: Option<&str>) -> Option<TaskIntent> {
    let trimmed = text.trim();
    let clean = trimmed.trim_end_matches(['?', '.', '!']).trim();
    let lower = clean.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "recall rules"
            | "list rules"
            | "show rules"
            | "learned rules"
            | "what rules have you learned"
            | "what fixes have you learned"
            | "what have you learned"
    ) {
        return Some(TaskIntent::RecallRules);
    }
    if let Some(rest) = lower
        .strip_prefix("train ")
        .or_else(|| lower.strip_prefix("learn from "))
        .or_else(|| lower.strip_prefix("scan and learn "))
        .or_else(|| lower.strip_prefix("learn "))
    {
        let offset = clean.len() - rest.len();
        let target = clean[offset..]
            .split_whitespace()
            .next()?
            .trim_matches(['`', ',', ';']);
        if !target.is_empty()
            && (target.contains('/')
                || target.contains('.')
                || target == "crates"
                || target == "src"
                || target == "docs"
                || Path::new(target).exists())
        {
            return Some(TaskIntent::Learn {
                path: target.to_string(),
            });
        }
    }
    let queue_path = source
        .filter(|s| {
            let l = s.to_ascii_lowercase();
            l.ends_with(".md")
        })
        .unwrap_or("tasks.md")
        .to_string();
    if matches!(
        lower.as_str(),
        "solve next open task" | "solve next task" | "next open task" | "run next task"
    ) {
        return Some(TaskIntent::SolveQueue {
            path: queue_path,
            all: false,
            id: None,
        });
    }
    if matches!(
        lower.as_str(),
        "solve all open tasks" | "solve all tasks" | "run all open tasks" | "run all tasks"
    ) {
        return Some(TaskIntent::SolveQueue {
            path: queue_path,
            all: true,
            id: None,
        });
    }
    if let Some(id_rest) = lower
        .strip_prefix("solve task ")
        .or_else(|| lower.strip_prefix("run task "))
        .or_else(|| {
            source
                .is_some_and(|s| s.to_ascii_lowercase().ends_with("tasks.md"))
                .then(|| lower.strip_prefix("solve "))
                .flatten()
        })
    {
        let offset = clean.len() - id_rest.len();
        let id = clean[offset..].split_whitespace().next()?.trim_matches('`');
        if !id.is_empty() {
            return Some(TaskIntent::SolveQueue {
                path: queue_path,
                all: false,
                id: Some(id.to_string()),
            });
        }
    }
    if let Some(rest) = lower.strip_prefix("replace ").map(|_| clean[8..].trim())
        && let Some((path, old, new)) = parse_natural_replace(rest)
    {
        return Some(TaskIntent::Replace { path, old, new });
    }
    if let Some(rest) = lower.strip_prefix("compare ").map(|_| clean[8..].trim()) {
        let tokens: Vec<&str> = rest
            .split_whitespace()
            .filter(|t| {
                !matches!(
                    t.to_ascii_lowercase().as_str(),
                    "and" | "vs" | "with" | "to"
                )
            })
            .map(|t| t.trim_matches(['`', ',', '.']))
            .filter(|t| !t.is_empty())
            .collect();
        if tokens.len() == 2 {
            return Some(TaskIntent::Compare {
                left: tokens[0].to_string(),
                right: tokens[1].to_string(),
            });
        }
    }
    if let Some(rest) = lower.strip_prefix("check ").map(|_| clean[6..].trim()) {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let first = words.first()?.trim_matches('`');
        let exists_cue = words
            .get(1)
            .map(|word| word.trim_matches(['`', '.']).to_ascii_lowercase())
            .is_some_and(|word| matches!(word.as_str(), "exists" | "exist" | "present"));
        if (first.contains('/') || first.contains('.'))
            && !first.contains(':')
            && words.len() == 2
            && exists_cue
        {
            return Some(TaskIntent::Check {
                path: first.to_string(),
            });
        }
    }
    None
}

/// Extract an optional deterministic action from a task item. Checks an
/// explicit `Action:` clause first, then falls back to plain-prose
/// `classify_task_intent` on the item body (before `Falsifier:`).
pub fn extract_task_action(task: &TaskItem) -> Option<TaskAction> {
    let raw = if let Some((_, tail)) = task
        .body
        .split_once("Action:")
        .or_else(|| task.body.split_once("Actions:"))
    {
        tail
    } else {
        task.body.as_str()
    };
    let raw = raw
        .split("Falsifier:")
        .next()
        .unwrap_or(raw)
        .split("Falsifiers:")
        .next()
        .unwrap_or(raw)
        .trim()
        .trim_end_matches('.');
    let lower = raw.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("distill ").map(|_| raw[8..].trim()) {
        let mut code = None;
        let mut target = String::new();
        let mut action = None;
        let mut arg = None;
        for (k, v) in parse_kv_pairs(rest) {
            match k.as_str() {
                "code" => code = Some(v),
                "target" => target = v,
                "action" => action = Some(v),
                "arg" => arg = Some(v),
                _ => {}
            }
        }
        let code = code?;
        let action = action?;
        let arg = arg.unwrap_or_else(|| target.clone());
        return Some(TaskAction::Distill {
            code,
            target,
            action,
            arg,
        });
    }
    match classify_task_intent(raw, None)? {
        TaskIntent::Compare { left, right } => Some(TaskAction::Compare { left, right }),
        TaskIntent::Check { path } => Some(TaskAction::Check { path }),
        TaskIntent::Replace { path, old, new } => Some(TaskAction::Replace { path, old, new }),
        TaskIntent::RecallRules | TaskIntent::Learn { .. } | TaskIntent::SolveQueue { .. } => None,
    }
}

/// Parse either `distill: code=..., target=..., action=..., arg=...` or
/// `remember fix: <code> on <target> -> <action>(<arg>)` into one shared form.
pub fn parse_distill_prompt(
    text: &str,
) -> Option<(FailureSignature, String, String, String, String)> {
    let trimmed = text.trim();
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("distill:").map(|_| &trimmed[8..]) {
        let mut code = None;
        let mut target = String::new();
        let mut action = None;
        let mut arg = None;
        let mut outcome = "verified".to_string();
        let mut party = "serve".to_string();
        for (k, v) in parse_kv_pairs(rest) {
            match k.as_str() {
                "code" => code = Some(v),
                "target" => target = v,
                "action" => action = Some(v),
                "arg" => arg = Some(v),
                "outcome" => outcome = v,
                "party" => party = v,
                _ => {}
            }
        }
        let (code, action) = (code?, action?);
        let arg = arg.unwrap_or_else(|| target.clone());
        return Some((
            FailureSignature::new(&code, &target, ""),
            action,
            arg,
            outcome,
            party,
        ));
    }
    let rest = lower
        .strip_prefix("remember fix:")
        .or_else(|| lower.strip_prefix("learn rule:"))
        .map(|_| {
            let idx = trimmed.find(':').unwrap_or(0) + 1;
            trimmed[idx..].trim()
        })?;
    let (lhs, rhs) = rest.split_once("->")?;
    let lhs = lhs.trim();
    let (code, target) = lhs
        .split_once(" on ")
        .map(|(c, t)| (c.trim(), t.trim()))
        .unwrap_or((lhs, ""));
    let rhs = rhs.trim();
    let (action, arg) = if let Some((kind, inner)) = rhs.split_once('(') {
        let arg = inner.strip_suffix(')').unwrap_or(inner).trim();
        (kind.trim(), if arg.is_empty() { target } else { arg })
    } else {
        (rhs, target)
    };
    if code.is_empty() || action.is_empty() {
        return None;
    }
    Some((
        FailureSignature::new(code, target, ""),
        action.to_string(),
        arg.to_string(),
        "verified".to_string(),
        "serve".to_string(),
    ))
}

fn execute_task_action(
    root: &Path,
    action: &TaskAction,
    write: bool,
    party: &str,
) -> Result<(bool, String, String, Option<FailureSignature>), String> {
    match action {
        TaskAction::Compare { left, right } => {
            let label = format!("compare {left} {right}");
            let lp = root.join(left);
            let rp = root.join(right);
            let lt = std::fs::read_to_string(&lp)
                .map_err(|error| format!("{}: {error}", lp.display()))?;
            let rt = std::fs::read_to_string(&rp)
                .map_err(|error| format!("{}: {error}", rp.display()))?;
            let report = compare_sources(left, &lt, right, &rt);
            if report.destructive.is_empty() {
                Ok((
                    true,
                    label,
                    format!(
                        "constructive={} destructive=0 left_only={} right_only={}",
                        report.constructive.len(),
                        report.left_only.len(),
                        report.right_only.len()
                    ),
                    None,
                ))
            } else {
                let first = &report.destructive[0];
                let detail = format!(
                    "destructive={}: {} ({}:{}) vs {} ({}:{})",
                    report.destructive.len(),
                    first.left.text,
                    first.left.source,
                    first.left.span,
                    first.right.text,
                    first.right.source,
                    first.right.span
                );
                Ok((
                    false,
                    label,
                    detail.clone(),
                    Some(FailureSignature::new("contradiction", left, &detail)),
                ))
            }
        }
        TaskAction::Check { path } => {
            let label = format!("check {path}");
            let full = root.join(path);
            if full.exists() {
                Ok((true, label, format!("exists: {path}"), None))
            } else {
                let detail = format!("missing file `{path}`");
                Ok((
                    false,
                    label,
                    detail.clone(),
                    Some(FailureSignature::new(
                        "missing_snapshot_files",
                        path,
                        &detail,
                    )),
                ))
            }
        }
        TaskAction::Replace { path, old, new } => {
            let label = format!("replace {path}");
            if !write {
                return Ok((
                    true,
                    label,
                    format!("preview replace in {path}: `{old}` -> `{new}`"),
                    None,
                ));
            }
            let full = root.join(path);
            let text = std::fs::read_to_string(&full)
                .map_err(|error| format!("{}: {error}", full.display()))?;
            let count = text.matches(old.as_str()).count();
            if count == 0 {
                let detail = format!("old text not found in `{path}`");
                return Ok((
                    false,
                    label,
                    detail.clone(),
                    Some(FailureSignature::new("missing_match", path, &detail)),
                ));
            }
            if count > 1 {
                let detail = format!("ambiguous match ({count} hits) in `{path}`");
                return Ok((
                    false,
                    label,
                    detail.clone(),
                    Some(FailureSignature::new("ambiguous_match", path, &detail)),
                ));
            }
            let updated = text.replacen(old.as_str(), new.as_str(), 1);
            std::fs::write(&full, updated)
                .map_err(|error| format!("{}: {error}", full.display()))?;
            Ok((
                true,
                label,
                format!("replaced 1 occurrence in {path}"),
                None,
            ))
        }
        TaskAction::Distill {
            code,
            target,
            action,
            arg,
        } => {
            let label = format!("distill {code} -> {action}");
            let failure = FailureSignature::new(code, target, "");
            let rule = compile_causal_rule(&failure, action, arg, "verified");
            if !write {
                return Ok((
                    true,
                    label,
                    format!(
                        "preview rule {}({})",
                        rule.action_kind, rule.action_template
                    ),
                    None,
                ));
            }
            let model_dir = privacy::model_dir_for(Some(root));
            let _ = record_causal_rule(root, model_dir.as_deref(), party, &rule)?;
            Ok((
                true,
                label,
                format!(
                    "distilled {} -> {}({})",
                    rule.code, rule.action_kind, rule.action_template
                ),
                None,
            ))
        }
    }
}

/// Extract a backticked verification command from a task's `Falsifier:` clause.
pub fn extract_falsifier_command(task: &TaskItem) -> Option<String> {
    let falsifier = task.falsifier.as_deref()?;
    let start = falsifier.find('`')?;
    let rest = &falsifier[start + 1..];
    let end = rest.find('`')?;
    let cmd = rest[..end].trim();
    let allowed = ["cargo ", "true", "false", "test ", "git diff --check"];
    allowed
        .iter()
        .any(|prefix| cmd == *prefix || cmd.starts_with(prefix))
        .then(|| cmd.to_string())
}

/// Preview or execute one parsed task (optional deterministic `Action:` plus
/// `Falsifier:` command) under `root`. When `write` is true and `tasks_path` is
/// provided, updates `[x]` on pass and `[~]` on failure (with a `self_heal`
/// proposal on structured failures).
pub fn run_task_item(
    root: &Path,
    tasks_path: Option<&Path>,
    task: &TaskItem,
    write: bool,
) -> Result<TaskRunReport, String> {
    run_task_item_for_party(root, tasks_path, task, write, "default")
}

pub fn run_task_item_for_party(
    root: &Path,
    tasks_path: Option<&Path>,
    task: &TaskItem,
    write: bool,
    party: &str,
) -> Result<TaskRunReport, String> {
    let action = extract_task_action(task);
    let command = extract_falsifier_command(task);
    if action.is_none() && command.is_none() {
        return Ok(TaskRunReport {
            id: task.id.clone(),
            status: "preview".to_string(),
            action: None,
            command: None,
            witness: "no executable action or falsifier command declared".to_string(),
            self_heal: None,
            updated_file: false,
        });
    }
    if !write {
        let mut action_label = None;
        let mut witness =
            "preview only; pass write:true to execute and update checkbox".to_string();
        if let Some(ref act) = action {
            let (_, label, preview, _) = execute_task_action(root, act, false, party)?;
            action_label = Some(label);
            witness = preview;
        }
        return Ok(TaskRunReport {
            id: task.id.clone(),
            status: "preview".to_string(),
            action: action_label,
            command,
            witness,
            self_heal: None,
            updated_file: false,
        });
    }
    let mut action_label = None;
    let mut action_witness = String::new();
    if let Some(ref act) = action {
        let (ok, label, detail, failure) = execute_task_action(root, act, true, party)?;
        action_label = Some(label);
        action_witness = detail;
        if !ok {
            let updated_file = match tasks_path {
                Some(path) => update_task_marker(path, &task.id, '~')?,
                None => false,
            };
            let recalled = recall_causal_rules(root, party).unwrap_or_default();
            let self_heal = failure
                .as_ref()
                .and_then(|sig| plan_self_heal(sig, &recalled));
            return Ok(TaskRunReport {
                id: task.id.clone(),
                status: "failed".to_string(),
                action: action_label,
                command,
                witness: action_witness,
                self_heal,
                updated_file,
            });
        }
    }
    let (passed, witness) = if let Some(ref cmd) = command {
        let output = std::process::Command::new("bash")
            .arg("-o")
            .arg("pipefail")
            .arg("-c")
            .arg(cmd)
            .current_dir(root)
            .output()
            .map_err(|error| format!("run_task `{}`: {error}", task.id))?;
        let passed = output.status.success();
        let tail: String = String::from_utf8_lossy(if passed {
            &output.stdout
        } else {
            &output.stderr
        })
        .lines()
        .rev()
        .take(3)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(" | ");
        let tail = if tail.is_empty() {
            format!("exit {}", output.status.code().unwrap_or(-1))
        } else {
            tail
        };
        let combined = if action_witness.is_empty() {
            tail
        } else {
            format!("{action_witness} | {tail}")
        };
        (passed, combined)
    } else {
        (true, action_witness)
    };
    let updated_file = match tasks_path {
        Some(path) => update_task_marker(path, &task.id, if passed { 'x' } else { '~' })?,
        None => false,
    };
    let self_heal = if passed {
        None
    } else {
        let recalled = recall_causal_rules(root, party).unwrap_or_default();
        extract_failure_signature("run_task", &witness)
            .and_then(|sig| plan_self_heal(&sig, &recalled))
    };
    Ok(TaskRunReport {
        id: task.id.clone(),
        status: if passed { "passed" } else { "failed" }.to_string(),
        action: action_label,
        command,
        witness,
        self_heal,
        updated_file,
    })
}

/// Execute open tasks in sequence, stopping at the first failure to save LLM
/// round-trips and returning a compact 1-line-per-task digest.
pub fn run_task_batch(
    root: &Path,
    tasks_path: Option<&Path>,
    items: &[TaskItem],
    write: bool,
    party: &str,
) -> Result<TaskBatchReport, String> {
    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut previewed = 0usize;
    let mut stopped_at = None;
    let mut reports = Vec::new();
    let mut parts = Vec::new();
    for item in items.iter().filter(|item| item.status != "done") {
        let report = run_task_item_for_party(root, tasks_path, item, write, party)?;
        match report.status.as_str() {
            "passed" => {
                passed += 1;
                parts.push(format!("{}: ok", report.id));
            }
            "failed" => {
                failed += 1;
                stopped_at = Some(report.id.clone());
                let heal = report
                    .self_heal
                    .as_ref()
                    .map(|p| format!(" -> self_heal: {}({})", p.action_kind, p.argument))
                    .unwrap_or_default();
                parts.push(format!("{}: failed ({}){heal}", report.id, report.witness));
                reports.push(report);
                break;
            }
            _ => {
                previewed += 1;
                parts.push(format!("{}: preview", report.id));
            }
        }
        reports.push(report);
    }
    let header = if let Some(ref id) = stopped_at {
        format!("batch: {passed} passed, {failed} failed, {previewed} preview (stopped at {id})")
    } else {
        format!("batch: {passed} passed, {failed} failed, {previewed} preview")
    };
    let digest = if parts.is_empty() {
        header
    } else {
        format!("{header} | {}", parts.join(" | "))
    };
    Ok(TaskBatchReport {
        passed,
        failed,
        previewed,
        stopped_at,
        digest,
        reports,
    })
}

/// One unified folding operation: every learning and field event enters the
/// implicate whole through one enum instead of scattered parallel primitives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fold {
    /// Enfold delexicalized forms/templates/frames from prose or code.
    Source {
        kind: String,
        origin: String,
        text: String,
    },
    /// Enfold purely in-memory into an already-loaded pool (batch scans).
    Pool { kind: String, text: String },
    /// Induce novel AST-LGG `induced_code_form` skeletons from Rust source.
    Induced { source: String },
    /// Materialize envelope from an observed signature + governing `code_form`.
    Signature {
        signature: ObservedSignature,
        form: String,
    },
    /// Enfold a runtime seed catalog law.
    Seed {
        law: crate::holon_induction::SeedLaw,
    },
    /// Quiet an active/latent form with a blinded counterexample reference.
    Quiet {
        candidate: BlindedCandidate,
        counterexample_ref: String,
    },
}

/// One unified unfolding projection: every application/answer path projects
/// the implicate whole outward into an explicit advancement plan.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnfoldPlan {
    pub form: String,
    pub kind: String,
    pub activity: String,
    pub principle: String,
    pub steps: Vec<String>,
    pub source_refs: Vec<String>,
    pub governing_laws: Vec<String>,
    pub advance: String,
}

/// Project one enfolded form record outward into an application plan, naming
/// the exact advancement path (preview synthesis, reframing, or abstention).
pub fn unfold_record(rec: &privacy::StagingRecord) -> UnfoldPlan {
    let mut normalized = rec.clone();
    normalized.recompute_activity();
    let shape = normalized
        .candidate
        .pattern
        .get("shape")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| normalized.candidate.kind.clone());
    let principle = normalized
        .candidate
        .pattern
        .get("principle")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let steps: Vec<String> = normalized
        .candidate
        .pattern
        .get("skeleton")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let advance = match normalized.candidate.kind.as_str() {
        "code_form" => match shape.as_str() {
            "lookup_or_compute_cache"
            | "bounded_retry_loop"
            | "atomic_stage_commit"
            | "load_parse_validate_default"
            | "preview_gate_commit" => "synthesize_preview".to_string(),
            "delexicalize_and_stage" => "privacy_membrane".to_string(),
            other => format!("plan_from_skeleton:{other}"),
        },
        "epistemic_law" | "safety_law" | "durability_law" | "privacy_law" => {
            "governance_constraint".to_string()
        }
        "process_law" | "learning_law" => "route_active_information".to_string(),
        "book_principle" => "reasoning_frame".to_string(),
        "causal_rule" => "one_shot_recovery".to_string(),
        "induced_code_form" => "candidate_skeleton".to_string(),
        _ => "observe".to_string(),
    };
    UnfoldPlan {
        form: shape.clone(),
        kind: normalized.candidate.kind,
        activity: format!("{:?}", normalized.activity).to_ascii_lowercase(),
        principle,
        steps,
        source_refs: normalized.source_refs.into_iter().collect(),
        governing_laws: normalized
            .candidate
            .tags
            .into_iter()
            .filter(|t| t != &shape && t != "code_form" && t != "induced")
            .collect(),
        advance,
    }
}

/// Pure Fold dispatcher: every learning path enters the implicate whole here.
pub fn fold(model_dir: &Path, party: &str, origin: &str, op: Fold) -> Result<Vec<String>, String> {
    let default_origin = if origin.trim().is_empty() {
        format!("session:{party}")
    } else {
        origin.to_string()
    };
    match op {
        Fold::Source { kind, origin, text } => {
            let effective_origin = if origin.trim().is_empty() {
                default_origin.clone()
            } else {
                origin
            };
            if kind == "code" {
                let induced = crate::holon_induction::induce_code_forms_from_source(&text);
                if !induced.is_empty() {
                    let mut pool = privacy::load_staging(model_dir)?;
                    let added = crate::holon_induction::enfold_induced_into_pool(
                        &mut pool,
                        party,
                        &effective_origin,
                        induced,
                    );
                    if added > 0 {
                        privacy::save_staging(model_dir, &pool)?;
                    }
                }
            }
            Ok(
                enfold_source(model_dir, party, &effective_origin, &kind, &text)?
                    .into_iter()
                    .map(|(s, _)| s)
                    .collect(),
            )
        }
        Fold::Pool { kind, text } => {
            let mut pool = privacy::load_staging(model_dir)?;
            let party_ref = privacy::blind_party(party);
            let safe = privacy::safe_origin_label(&format!("session:{party}"));
            let (outcomes, dirty) = enfold_into_pool(&mut pool, &party_ref, &safe, &kind, &text);
            if dirty {
                privacy::save_staging(model_dir, &pool)?;
            }
            Ok(outcomes.into_iter().map(|(s, _)| s).collect())
        }
        Fold::Induced { source } => {
            let induced = crate::holon_induction::induce_code_forms_from_source(&source);
            let mut pool = privacy::load_staging(model_dir)?;
            let added = crate::holon_induction::enfold_induced_into_pool(
                &mut pool,
                party,
                &format!("session:{party}"),
                induced.clone(),
            );
            if added > 0 {
                privacy::save_staging(model_dir, &pool)?;
            }
            Ok(crate::holon_induction::summarize_induced(&induced))
        }
        Fold::Signature { signature, form } => {
            let matched = MatchedCodePlan {
                shape: form,
                activity: "active".to_string(),
                slots: Vec::new(),
                skeleton: Vec::new(),
                principle: String::new(),
                source_refs: Vec::new(),
                governing_laws: Vec::new(),
            };
            let prompt_symbol = signature.symbol.clone();
            let spec = infer_task_spec_from_plans_and_sig(
                &prompt_symbol,
                std::slice::from_ref(&matched),
                Some(signature),
            )
            .ok_or_else(|| "fold: signature did not yield a task spec".to_string())?;
            Ok(vec![spec.generate_code_prompt])
        }
        Fold::Seed { law } => {
            let candidate = BlindedCandidate {
                kind: law.kind,
                pattern: json!({
                    "shape": law.shape,
                    "principle": law.principle,
                    "source_kind": "seed",
                }),
                tags: BTreeSet::from([law.tag, law.shape.clone()]),
            };
            let _ = privacy::enfold_form_with_origin(
                model_dir,
                party,
                &candidate,
                None,
                "library:seed-forms.json",
            )?;
            Ok(vec![law.shape])
        }
        Fold::Quiet {
            candidate,
            counterexample_ref,
        } => {
            let changed = privacy::quiet_form(model_dir, &candidate, &counterexample_ref)?;
            Ok(if changed {
                vec![counterexample_ref]
            } else {
                Vec::new()
            })
        }
    }
}

/// Pure Unfold dispatcher: every application path projects the implicate whole
/// outward through one call.
pub fn unfold_pool(pool: &privacy::StagingPool, activity_filter: Option<&str>) -> Vec<UnfoldPlan> {
    pool.records
        .iter()
        .map(unfold_record)
        .filter(|plan| activity_filter.is_none_or(|want| plan.activity == want))
        .collect()
}

/// Render compact text lines for a set of `UnfoldPlan`s (shared by CLI/MCP/HTTP).
pub fn render_unfold_plans(plans: &[UnfoldPlan]) -> String {
    plans
        .iter()
        .map(|p| {
            format!(
                "[{}] {} `{}` ({}) — {}",
                p.activity, p.kind, p.form, p.advance, p.principle
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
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
        let prompt =
            NormalizedPrompt::parse("What does a kidney do in 3 paragraphs? respond in json");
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

        let noun_process = "yes: 1 witness(es)\n  - Stedman p684 — a progressive degenerative process in the kidneys. [Observed]";
        assert!(
            check_mechanism_fit("What does a kidney do?", noun_process).is_err(),
            "noun `process` must not satisfy mechanism verb"
        );

        let phys_reply = "yes: 1 witness(es)\n  - Physiology p42 — The kidney filters waste products from the blood and regulates fluid balance. [Observed]";
        check_mechanism_fit("What does a kidney do?", phys_reply)
            .expect("mechanism clause must pass");
        let ocr_dict = "  - kidney — p546 — \"kid'ney [A. S. cwith, neere, kidney.] One of the two organs (L. ren, G. nephros) which excrete the urine.\"";
        check_mechanism_fit("What does a kidney do in 3 paragraphs?", ocr_dict)
            .expect("OCR headword with mechanism verb must pass");
        let ocr_def = "  - p546 — \"kid'ney [A. S. cwith.] One of the two organs (L. ren) which excrete the urine.\"";
        check_question_answer_fit("What is kidney?", ocr_def)
            .expect("OCR headword definition must pass");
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

    #[test]
    fn v16_benchmark_one_shot_causal_rule_recall_and_privacy_isolation() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-v16-rule-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let models = dir.join("models");
        std::fs::create_dir_all(&models).unwrap();

        let fail_a =
            FailureSignature::new("E0425", "dirty_alpha.rs", "cannot find symbol in repo A");
        let rule = compile_causal_rule(
            &fail_a,
            "snapshot_files",
            "overlay(dirty_alpha.rs)",
            "compile_green",
        );
        assert_eq!(rule.action_template, "overlay(?file)");
        assert!(
            !serde_json::to_string(&rule)
                .unwrap()
                .contains("dirty_alpha")
        );

        let first = record_causal_rule(&dir, Some(&models), "party_alpha", &rule)
            .unwrap()
            .expect("stage outcome");
        assert!(matches!(first, StageOutcome::Staged));

        let fail_b =
            FailureSignature::new("E0425", "dirty_beta.rs", "cannot find symbol in repo B");
        let alice_rules = recall_causal_rules(&dir, "party_alpha").unwrap();
        let (_, instantiated) = match_causal_rule(&fail_b, &alice_rules).expect("1-shot recall");
        assert_eq!(instantiated, "overlay(dirty_beta.rs)");
        assert!(recall_causal_rules(&dir, "party_beta").unwrap().is_empty());

        let second = record_causal_rule(&dir, Some(&models), "party_beta", &rule)
            .unwrap()
            .expect("stage outcome");
        assert!(matches!(second, StageOutcome::Promoted(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v16_benchmark_interference_agreement_contradiction_and_gaps() {
        let report = compare_sources(
            "spec.md",
            "The cache is bounded. The gate is enabled. The salt is external.",
            "code.rs",
            "The cache is bounded. The gate is not enabled. The hash is deterministic.",
        );
        assert_eq!(report.constructive.len(), 1);
        assert_eq!(report.destructive.len(), 1);
        assert_eq!(report.left_only.len(), 1);
        assert_eq!(report.right_only.len(), 1);
        let rendered = render_interference(&report);
        assert!(rendered.contains("constructive:") && rendered.contains("spec.md:line:1"));
        assert!(rendered.contains("destructive:") && rendered.contains("code.rs:line:1"));
        assert!(rendered.contains("left_only:") && rendered.contains("right_only:"));
    }

    #[test]
    fn v16_benchmark_self_heal_planner_prefers_recalled_rule() {
        let snap = FailureSignature::new("missing_snapshot_files", "lib.rs", "unresolved import");
        let prop = plan_self_heal(&snap, &[]).expect("built-in snapshot proposal");
        assert_eq!(prop.action_kind, "snapshot_files");
        assert_eq!(prop.argument, "lib.rs");
        assert!(prop.rule_key.is_none());

        let mech = FailureSignature::new("missing_mechanism", "kidney", "no verb clause");
        let mech_prop = plan_self_heal(&mech, &[]).expect("built-in mechanism proposal");
        assert_eq!(mech_prop.action_kind, "reframe_query");
        assert_eq!(mech_prop.argument, "What is kidney?");

        let custom = compile_causal_rule(&snap, "overlay_sibling", "?file", "compile_green");
        let recalled = plan_self_heal(&snap, &[custom]).expect("recalled rule proposal");
        assert_eq!(recalled.action_kind, "overlay_sibling");
        assert!(recalled.rule_key.is_some());

        let parsed = extract_failure_signature("read", "unknown: missing_mechanism on `liver`")
            .expect("failure sig");
        assert_eq!(parsed.code, "missing_mechanism");
        assert_eq!(parsed.target, "liver");
    }

    #[test]
    fn v16_benchmark_grounded_doc_drops_unspanned_and_contradictions() {
        let reference = vec![InterferenceClaim {
            source: "code.rs".to_string(),
            span: "line:42".to_string(),
            text: "The cache is bounded.".to_string(),
        }];
        let spans = vec![
            GroundedSpan {
                slot: "definition".to_string(),
                source: "spec.md".to_string(),
                span: "line:1".to_string(),
                text: "The cache is bounded.".to_string(),
            },
            GroundedSpan {
                slot: "mechanism".to_string(),
                source: "".to_string(),
                span: "line:2".to_string(),
                text: "Unspanned hallucinated claim.".to_string(),
            },
            GroundedSpan {
                slot: "constraints".to_string(),
                source: "draft.md".to_string(),
                span: "line:3".to_string(),
                text: "The cache is not bounded.".to_string(),
            },
        ];
        let report = generate_grounded_doc(
            "Cache",
            &["definition", "mechanism", "constraints", "examples"],
            &spans,
            &reference,
        );
        assert_eq!(report.filled_slots, vec!["definition"]);
        assert_eq!(
            report.unfilled_slots,
            vec!["mechanism", "constraints", "examples"]
        );
        assert_eq!(report.dropped_unspanned, 1);
        assert_eq!(report.dropped_contradictions.len(), 1);
        assert_eq!(report.unspanned_claims, 0);
        assert!(!report.markdown.contains("Unspanned hallucinated"));
        assert!(!report.markdown.contains("is not bounded"));
        assert!(report.markdown.contains("spec.md:line:1"));
    }

    #[test]
    fn v16_benchmark_task_outline_parser_and_executor_checkbox_gating() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-v16-task-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let tasks_file = dir.join("tasks.md");
        std::fs::write(
            &tasks_file,
            "# Tasks\n\n- `[ ]` **T1 — Pass check.** Run check. Falsifier: `true`.\n- `[ ]` **T2 — Fail check.** Run fail. Falsifier: `false`.\n",
        )
        .unwrap();
        let items = parse_tasks_md(&std::fs::read_to_string(&tasks_file).unwrap());
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "T1");
        assert_eq!(
            extract_falsifier_command(&items[0]).as_deref(),
            Some("true")
        );

        let preview = run_task_item(&dir, Some(&tasks_file), &items[0], false).unwrap();
        assert_eq!(preview.status, "preview");
        assert!(!preview.updated_file);

        let pass = run_task_item(&dir, Some(&tasks_file), &items[0], true).unwrap();
        assert_eq!(pass.status, "passed");
        assert!(pass.updated_file);

        let fail = run_task_item(&dir, Some(&tasks_file), &items[1], true).unwrap();
        assert_eq!(fail.status, "failed");
        assert!(fail.updated_file);

        let updated = std::fs::read_to_string(&tasks_file).unwrap();
        assert!(updated.contains("- `[x]` **T1"), "{updated}");
        assert!(updated.contains("- `[~]` **T2"), "{updated}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v16_benchmark_task_batch_executes_actions_and_stops_with_self_heal() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-v16-batch-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "hello world\n").unwrap();
        std::fs::write(dir.join("left.md"), "The cache is bounded.\n").unwrap();
        std::fs::write(dir.join("right.md"), "The cache is bounded.\n").unwrap();
        std::fs::write(dir.join("dup.txt"), "dup dup\n").unwrap();
        let tasks_file = dir.join("tasks.md");
        std::fs::write(
            &tasks_file,
            "\
- `[ ]` **B1 — Replace.** Action: replace a.txt \"world\" -> \"rheo\". Falsifier: `true`.
- `[ ]` **B2 — Compare.** Action: compare left.md right.md.
- `[ ]` **B3 — Distill.** Action: distill code=E0425 target=dirty_a.rs action=snapshot_files arg=overlay(dirty_a.rs).
- `[ ]` **B4 — Ambiguous.** Action: replace dup.txt \"dup\" -> \"one\".
- `[ ]` **B5 — Skipped.** Action: check a.txt.
",
        )
        .unwrap();
        let items = parse_tasks_md(&std::fs::read_to_string(&tasks_file).unwrap());
        let batch = run_task_batch(&dir, Some(&tasks_file), &items, true, "alice").unwrap();
        assert_eq!(batch.passed, 3, "{}", batch.digest);
        assert_eq!(batch.failed, 1, "{}", batch.digest);
        assert_eq!(batch.stopped_at.as_deref(), Some("B4"));
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "hello rheo\n"
        );
        let rules = recall_causal_rules(&dir, "alice").unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].action_template, "overlay(?file)");
        assert!(
            batch.digest.contains("self_heal: symbol_scope(dup.txt)"),
            "{}",
            batch.digest
        );
        let updated = std::fs::read_to_string(&tasks_file).unwrap();
        assert!(updated.contains("- `[x]` **B1"), "{updated}");
        assert!(updated.contains("- `[x]` **B2"), "{updated}");
        assert!(updated.contains("- `[x]` **B3"), "{updated}");
        assert!(updated.contains("- `[~]` **B4"), "{updated}");
        assert!(updated.contains("- `[ ]` **B5"), "{updated}");

        let (sig, action, arg, _, _) = parse_distill_prompt(
            "remember fix: E0425 on dirty_z.rs -> snapshot_files(overlay(dirty_z.rs))",
        )
        .expect("natural distill prompt");
        assert_eq!(sig.code, "e0425");
        assert_eq!(sig.target, "dirty_z.rs");
        assert_eq!(action, "snapshot_files");
        assert_eq!(arg, "overlay(dirty_z.rs)");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v17_benchmark_ask_task_intent() {
        assert_eq!(
            classify_task_intent("replace \"beta\" with \"gamma\" in note.txt", None),
            Some(TaskIntent::Replace {
                path: "note.txt".to_string(),
                old: "beta".to_string(),
                new: "gamma".to_string(),
            })
        );
        assert_eq!(
            classify_task_intent("compare left.md and right.md", None),
            Some(TaskIntent::Compare {
                left: "left.md".to_string(),
                right: "right.md".to_string(),
            })
        );
        assert_eq!(
            classify_task_intent("compare left.md right.md", None),
            Some(TaskIntent::Compare {
                left: "left.md".to_string(),
                right: "right.md".to_string(),
            })
        );
        assert_eq!(
            classify_task_intent("check src/lib.rs exists", None),
            Some(TaskIntent::Check {
                path: "src/lib.rs".to_string(),
            })
        );
        assert_eq!(classify_task_intent("check src/lib.rs", None), None);
        assert_eq!(
            classify_task_intent("what rules have you learned?", None),
            Some(TaskIntent::RecallRules)
        );
        assert_eq!(
            classify_task_intent("What have you learned?", None),
            Some(TaskIntent::RecallRules)
        );
        assert_eq!(
            classify_task_intent("train ./", None),
            Some(TaskIntent::Learn {
                path: "./".to_string()
            })
        );
        assert_eq!(
            classify_task_intent("learn src/", None),
            Some(TaskIntent::Learn {
                path: "src/".to_string()
            })
        );
        let diag = diagnose_unsolved_task("build a distributed neural cache optimizer", None);
        assert_eq!(diag.reason_code, "uninterpretable_task");
        assert!(diag.missing.len() >= 3, "{diag:?}");
        assert_eq!(
            classify_task_intent("solve next open task", Some("tasks.md")),
            Some(TaskIntent::SolveQueue {
                path: "tasks.md".to_string(),
                all: false,
                id: None,
            })
        );
        assert_eq!(
            classify_task_intent("solve all open tasks", Some("my_tasks.md")),
            Some(TaskIntent::SolveQueue {
                path: "my_tasks.md".to_string(),
                all: true,
                id: None,
            })
        );
        assert_eq!(
            classify_task_intent("solve T2", Some("tasks.md")),
            Some(TaskIntent::SolveQueue {
                path: "tasks.md".to_string(),
                all: false,
                id: Some("T2".to_string()),
            })
        );
        assert_eq!(classify_task_intent("What does a kidney do?", None), None);

        let plain_task = parse_tasks_md(
            "- [ ] **P1 — Update note.** Replace \"old\" with \"new\" in note.txt. Falsifier: `true`.",
        );
        assert_eq!(
            extract_task_action(&plain_task[0]),
            Some(TaskAction::Replace {
                path: "note.txt".to_string(),
                old: "old".to_string(),
                new: "new".to_string(),
            })
        );
    }

    #[test]
    fn holon_field_enfolds_whitepaper_and_activates_with_code() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-holon-field-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let models = dir.join("models");
        std::fs::create_dir_all(&models).unwrap();

        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let whitepaper = std::fs::read_to_string(repo_root.join("docs/whitepaper.md"))
            .expect("read docs/whitepaper.md");
        let staging_rs =
            std::fs::read_to_string(repo_root.join("crates/rheo-host/src/privacy/staging.rs"))
                .expect("read staging.rs");
        let router_rs =
            std::fs::read_to_string(repo_root.join("crates/rheo-host/src/holon_router.rs"))
                .expect("read holon_router.rs");

        // 1. Prose alone enfolds immediately at k = 1 as Latent (no unit test needed).
        let prose_res = enfold_from_content(&models, "reader_a", "prose", &whitepaper).unwrap();
        assert!(
            prose_res.len() >= 15,
            "expected 15+ whitepaper laws, got {}",
            prose_res.len()
        );
        assert!(
            prose_res
                .iter()
                .all(|(_, state)| *state == privacy::FormActivity::Latent),
            "single-channel prose must start Latent: {prose_res:?}"
        );
        let (l1, a1, q1) = privacy::field_counts(&models).unwrap();
        assert!(l1 >= 15 && a1 == 0 && q1 == 0, "{l1}/{a1}/{q1}");

        // 2. Code channel constructively activates overlapping forms symmetrically via DocCodeMatch.
        let code_res = enfold_from_content(&models, "reader_a", "code", &staging_rs).unwrap();
        let code_res2 = enfold_from_content(&models, "reader_a", "code", &router_rs).unwrap();
        assert!(
            code_res
                .iter()
                .chain(code_res2.iter())
                .any(|(_, state)| *state == privacy::FormActivity::Active),
            "expected DocCodeMatch activation: {code_res:?} {code_res2:?}"
        );
        let (_, a2, _) = privacy::field_counts(&models).unwrap();
        assert!(a2 >= 10, "expected 10+ Active forms, got {a2}");

        // 3. Privacy check: no raw repo paths or file names leak into shape-staging.rheom.
        let raw_pool = std::fs::read_to_string(models.join("shape-staging.rheom")).unwrap();
        assert!(!raw_pool.contains("docs/whitepaper.md"));
        assert!(!raw_pool.contains("staging.rs"));
        assert!(!raw_pool.contains("holon_router.rs"));

        // 4. Reflective quieting: counterexample demotes Active -> Quiescent without deleting.
        let first_active = privacy::load_staging(&models)
            .unwrap()
            .records
            .into_iter()
            .find(|r| r.activity == privacy::FormActivity::Active)
            .expect("active record");
        assert!(
            privacy::quiet_form(
                &models,
                &first_active.candidate,
                "counterexample:shadow_check"
            )
            .unwrap()
        );
        let (_, _, q3) = privacy::field_counts(&models).unwrap();
        assert_eq!(q3, 1);

        // Even re-reading the same form with DocCodeMatch keeps it Quiescent.
        let rechecked = privacy::enfold_form(
            &models,
            "reader_b",
            &first_active.candidate,
            Some(privacy::CorroborationChannel::DocCodeMatch),
        )
        .unwrap();
        assert_eq!(rechecked, privacy::FormActivity::Quiescent);

        let summary = render_field_summary(&models);
        assert!(
            summary.contains("active") && summary.contains("1 quiescent"),
            "{summary}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v18_cross_language_code_forms_unfold_with_laws_and_provenance() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-v18-code-forms-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let models = dir.join("models");
        std::fs::create_dir_all(&models).unwrap();

        // 1. Public library doc starts Latent with readable `library:*` provenance.
        let prose = "Always write state atomically via temp rename and validate schema on load. Keep Observed separate from Inferred. A named refusal prevents silent failure.";
        enfold_source(&models, "library", "library:handbook.md", "prose", prose).unwrap();
        let report_1 = render_forms_report(&models);
        assert!(report_1.contains("library:handbook.md"), "{report_1}");
        assert!(report_1.contains("atomic_stage_commit"), "{report_1}");
        assert!(report_1.contains("[latent]"), "{report_1}");

        // 2. Private session code activates matching forms via DocCodeMatch and blinds origin.
        let code = "fn save(p: &Path) -> Result<(), String> { let tmp = p.with_extension(\"tmp\"); fs::rename(tmp, p).map_err(|e| format!(\"{e}\"))?; if p.exists() { let _ = serde_json::from_str::<String>(\"\"); } return Err(\"nope\".into()); }";
        enfold_source(&models, "secret_alice", "src/secret.rs", "code", code).unwrap();
        let report_2 = render_forms_report(&models);
        assert!(report_2.contains("[active]"), "{report_2}");
        assert!(
            !report_2.contains("secret_alice"),
            "raw party leaked: {report_2}"
        );
        assert!(
            !report_2.contains("src/secret.rs"),
            "raw path leaked: {report_2}"
        );
        assert!(report_2.contains("session:"), "{report_2}");

        // 3. Task planning unfolds learned code_form + governing active laws hand-in-hand.
        let diag = diagnose_unsolved_task("build an atomic config loader", Some(&models));
        assert_eq!(diag.reason_code, "missing_knowledge", "{diag:?}");
        let spec = diag
            .inferred_spec
            .as_ref()
            .expect("should infer complete self-verified spec");
        assert_eq!(spec.target, "src/config_loader.rs");
        assert!(
            spec.tests
                .contains(&"missing_source_returns_default".to_string())
        );
        assert!(
            spec.tests
                .contains(&"atomic_write_leaves_no_tmp_file".to_string())
        );
        assert!(
            !spec.generate_code_prompt.contains("<args")
                && !spec.generate_code_prompt.contains("<file>")
                && !spec.generate_code_prompt.contains("<return")
                && !spec.generate_code_prompt.contains("<verifiable")
                && diag.suggested_next.contains("generate_code"),
            "{}\n{}",
            spec.generate_code_prompt,
            diag.suggested_next
        );
        let unknown = diagnose_unsolved_task("build a quantum toaster", Some(&models));
        assert_eq!(unknown.reason_code, "uninterpretable_task");
        assert!(unknown.inferred_spec.is_none());
        assert!(
            diag.matched_plans
                .iter()
                .any(|p| p.shape == "atomic_stage_commit" && p.activity == "active"),
            "{diag:?}"
        );
        assert!(
            diag.matched_plans
                .iter()
                .any(|p| p.shape == "load_parse_validate_default"),
            "{diag:?}"
        );
        assert!(
            diag.matched_plans
                .iter()
                .any(|p| !p.governing_laws.is_empty()),
            "expected governing active laws paired with code form: {diag:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v19_observes_real_sql_query_signature_for_caching_task() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-v19-sql-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let models = dir.join("models");
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(
            dir.join("SQL.rs"),
            r#"
pub struct Db;
impl Db {
    pub async fn query(
        &self,
        sql: &str,
        params: &BTreeMap<String, Vec<u8>>,
    ) -> Result<Vec<String>, DbError> {
        Ok(vec![])
    }
}
"#,
        )
        .unwrap();
        enfold_source(
            &models,
            "library",
            "library:cache.md",
            "prose",
            "Use a cache keyed by stamp.",
        )
        .unwrap();

        let task = "add data caching to query method in SQL.rs";
        assert!(looks_like_coding_task(task));
        let diag = diagnose_unsolved_task_at(task, Some(&dir), Some(&models));
        assert_eq!(diag.reason_code, "missing_knowledge", "{diag:?}");
        let spec = diag
            .inferred_spec
            .as_ref()
            .expect("must derive spec from real SQL.rs signature");
        assert_eq!(spec.source_basis, "observed");
        assert_eq!(spec.target, "SQL.rs");
        assert_eq!(
            spec.inputs,
            "&self, sql: &str, params: &BTreeMap<String, Vec<u8>>"
        );
        assert_eq!(spec.outputs, "Result<Vec<String>, DbError>");
        assert!(
            spec.tests.contains(&"cache_does_not_store_err".to_string()),
            "{:?}",
            spec.tests
        );
        assert!(
            spec.assumptions
                .iter()
                .any(|a| a.contains("Shared/read-only receiver") && a.contains("Mutex")),
            "{:?}",
            spec.assumptions
        );
        assert!(
            spec.assumptions
                .iter()
                .any(|a| a.contains("pub async fn query")),
            "{:?}",
            spec.assumptions
        );
        assert!(
            spec.acceptance
                .contains("transient `Err(DbError)` bypasses cache"),
            "{}",
            spec.acceptance
        );

        // Prove transducer is language-neutral: same laws fire on a non-Rust semantic AST.
        let ts_sig = ObservedSignature {
            language: "typescript".to_string(),
            file: "db.ts".to_string(),
            symbol: "fetch".to_string(),
            receiver: Some("this".to_string()),
            receiver_access: ReceiverAccess::Shared,
            params: vec![
                ("id".to_string(), "string".to_string()),
                ("buf".to_string(), "MutableBuffer".to_string()),
            ],
            param_access: vec![ParamAccess::Immutable, ParamAccess::Mutable],
            return_type: Some("Promise<Row | Error>".to_string()),
            return_effect: ReturnEffect::Fallible {
                ok: "Row".to_string(),
                err: Some("Error".to_string()),
            },
            is_async: true,
            is_pub: true,
            result_ok: None,
            result_err: None,
            option_inner: None,
        };
        let ts_spec = infer_task_spec_from_plans_and_sig(
            "add caching to fetch",
            &diag.matched_plans,
            Some(ts_sig),
        )
        .expect("ts spec");
        assert!(
            ts_spec
                .tests
                .contains(&"cache_does_not_store_err".to_string())
        );
        assert!(
            ts_spec
                .assumptions
                .iter()
                .any(|a| a.contains("buf: MutableBuffer") && a.contains("not directly keyable")),
            "{:?}",
            ts_spec.assumptions
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
