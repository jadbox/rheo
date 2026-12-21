//! Phases 11.3 & 11.4 (decision 0201, `personality.md`):
//! - **11.3 No-new-claim & stance gate:** a template may contain only typed
//!   envelope slots (`{answer}`, `{reason}`, `{next}`, `{basis}`) and closed
//!   act signposts. Any injected number, currency, or undeclared token refuses
//!   with `injected_claim`.
//! - **11.4 Data register renderer:** enforces `CONTRACTION_ENABLE = FALSE` and
//!   `FILLER_SUPPRESSION = TRUE` outside direct double-quoted spans, refuses
//!   `Solicit` without a non-empty `Next`, and renders byte-identically.

use super::catalog::{ResponseCatalog, ResponseContext, ResponseKind};
use crate::{Act, Basis, Body, Envelope, Response};

/// Closed set of allowed non-slot signpost tokens in a `ResponseKind.template`.
/// No numbers, currency, entity names, or factual atoms may appear here.
const ACT_TOKENS: &[&str] = &[
    "inferred",
    "declared",
    "refused",
    "unknown",
    "first",
    "second",
    "conversely",
    "in",
    "summary",
    "next",
    "note",
    "source",
];

/// Closed contraction list (`personality.md` §2.0: `CONTRACTION_ENABLE = FALSE`).
const CONTRACTIONS: &[&str] = &[
    "i'm",
    "don't",
    "can't",
    "won't",
    "isn't",
    "aren't",
    "wasn't",
    "weren't",
    "doesn't",
    "didn't",
    "haven't",
    "hasn't",
    "hadn't",
    "wouldn't",
    "couldn't",
    "shouldn't",
    "it's",
    "that's",
    "there's",
    "we're",
    "they're",
    "you're",
    "let's",
];

/// Closed filler/apology/sycophancy/hedge phrases (`personality.md` §3.0:
/// `FILLER_SUPPRESSION = TRUE`).
const FILLER_PHRASES: &[&str] = &[
    "great question",
    "of course",
    "happy to",
    "glad to",
    "sort of",
    "kind of",
];

const FILLER_WORDS: &[&str] = &[
    "sorry",
    "apologies",
    "apologize",
    "absolutely",
    "certainly",
    "delighted",
    "awesome",
    "wonderful",
    "amazing",
    "hopefully",
    "probably",
    "maybe",
];

/// Typed slots extracted strictly from an `Envelope`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvelopeSlots {
    pub answer: String,
    pub reason: String,
    pub next: String,
    pub basis: String,
}

impl EnvelopeSlots {
    pub fn from_envelope(envelope: &Envelope) -> Self {
        let answer = match &envelope.body {
            Body::Rows(rows) => rows.first().map(extract_detail).unwrap_or_default(),
            Body::Artifact(artifact) => artifact.rendered.clone(),
            Body::Plan(plan) => format!(
                "plan: {} step(s), {} deferred, max_steps {}",
                plan.steps.len(),
                plan.deferred.len(),
                plan.max_steps
            ),
        };
        let reason = if envelope.reason.is_empty() {
            envelope.reason_code.clone()
        } else {
            format!("{} ({})", envelope.reason, envelope.reason_code)
        };
        let next = envelope.next.join(" ");
        let basis = basis_label(&envelope.source);
        Self {
            answer,
            reason,
            next,
            basis,
        }
    }
}

fn extract_detail(row: &crate::Json) -> String {
    let rendered = row.render();
    // `rheo_effect::row(label, detail)` renders `{"label":"...","detail":"..."}`.
    if let Some((_, rest)) = rendered.split_once("\"detail\":\"")
        && let Some((detail, _)) = rest.split_once('"')
    {
        return detail.to_string();
    }
    rendered
}

fn basis_label(basis: &Basis) -> String {
    match basis {
        Basis::Declared => "declared".to_string(),
        Basis::Book { name, page, .. } => format!("{name} p{page}"),
        Basis::Library { entry } => format!("library:{entry}"),
        Basis::Explicit { target } => target.clone(),
        Basis::Attested { source, line } => format!("{source}:{line}"),
        Basis::External { tool, uri } => match uri {
            Some(uri) => format!("external:{tool} ({uri})"),
            None => format!("external:{tool}"),
        },
        Basis::None => "none".to_string(),
    }
}

/// 11.3 no-new-claim gate: every token in `template` must be either a known
/// typed slot (`{answer}`, `{reason}`, `{next}`, `{basis}`) or a declared
/// signpost in `ACT_TOKENS`. Any number, currency, or undeclared word refuses.
pub fn validate_template(template: &str) -> Result<(), String> {
    for raw in template.split_whitespace() {
        if matches!(raw, "{answer}" | "{reason}" | "{next}" | "{basis}") {
            continue;
        }
        if raw.starts_with('{') && raw.ends_with('}') {
            return Err(format!("unknown_slot: `{raw}`"));
        }
        let cleaned = raw
            .trim_matches(|ch: char| matches!(ch, ':' | ',' | '.' | ';' | '!' | '?'))
            .to_ascii_lowercase();
        if cleaned.is_empty() {
            continue;
        }
        if cleaned.chars().any(|ch| ch.is_ascii_digit() || ch == '$')
            || !ACT_TOKENS.contains(&cleaned.as_str())
        {
            return Err(format!("injected_claim: `{raw}` is not a declared act token"));
        }
    }
    Ok(())
}

/// 11.4 Data register token gate: rejects contractions and social filler
/// outside direct double-quoted spans (`"..."`).
pub fn check_data_register(text: &str) -> Result<(), String> {
    let unquoted = strip_double_quoted(text);
    let lower = unquoted.to_ascii_lowercase();
    for phrase in FILLER_PHRASES {
        if lower.contains(phrase) {
            return Err(format!("filler_forbidden: `{phrase}`"));
        }
    }
    for token in lower.split_whitespace() {
        let word = token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '\'');
        if CONTRACTIONS.contains(&word) {
            return Err(format!("contraction_forbidden: `{word}`"));
        }
        if FILLER_WORDS.contains(&word) {
            return Err(format!("filler_forbidden: `{word}`"));
        }
    }
    Ok(())
}

fn strip_double_quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_quotes = false;
    for ch in text.chars() {
        if ch == '"' {
            in_quotes = !in_quotes;
            out.push(' ');
        } else if !in_quotes {
            out.push(ch);
        }
    }
    out
}

/// Render an `Envelope` through `catalog` under `ctx`, enforcing:
/// 1. Catalog selection (`no_response_kind` on miss).
/// 2. No-new-claim template check (`injected_claim`).
/// 3. Legal solicitation (`Solicit` requires non-empty `envelope.next`).
/// 4. Data register token gate on the rendered text.
pub fn render(
    catalog: &ResponseCatalog,
    envelope: &Envelope,
    ctx: &ResponseContext,
) -> Result<Response, String> {
    let kind = catalog.select(ctx).map_err(str::to_string)?;
    render_kind(kind, envelope)
}

pub fn render_kind(kind: &ResponseKind, envelope: &Envelope) -> Result<Response, String> {
    validate_template(kind.template)?;
    if kind.acts.contains(&Act::Solicit) && envelope.next.is_empty() {
        return Err("solicit_without_next: Solicit requires a non-empty Next".to_string());
    }
    let slots = EnvelopeSlots::from_envelope(envelope);
    let text = kind
        .template
        .replace("{answer}", &slots.answer)
        .replace("{reason}", &slots.reason)
        .replace("{next}", &slots.next)
        .replace("{basis}", &slots.basis)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    check_data_register(&text)?;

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
    Ok(Response {
        acts: kind.acts.to_vec(),
        text,
        cited,
        next: envelope.next.clone(),
        insights: Vec::new(),
        suggested_follow_ups: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::catalog::{Frame, Guard, default_catalog};
    use crate::{Intent, Next, ResponseTier, Status, row};

    #[test]
    fn template_injection_of_currency_number_or_name_refuses() {
        assert!(validate_template("{answer}").is_ok());
        assert!(validate_template("Inferred: {answer} {next}").is_ok());
        assert!(validate_template("The price is $5 {answer}")
            .unwrap_err()
            .starts_with("injected_claim"));
        assert!(validate_template("42 {answer}")
            .unwrap_err()
            .starts_with("injected_claim"));
        assert!(validate_template("Socrates {answer}")
            .unwrap_err()
            .starts_with("injected_claim"));
    }

    #[test]
    fn data_register_rejects_contractions_and_filler_outside_quotes() {
        assert!(check_data_register("I am Rheo. I do not guess. Probability is 94.2%.").is_ok());
        assert!(check_data_register("He said \"I'm sorry, it's wonderful\".").is_ok());
        assert!(check_data_register("I'm Rheo.")
            .unwrap_err()
            .starts_with("contraction_forbidden"));
        assert!(check_data_register("Sorry, no answer.")
            .unwrap_err()
            .starts_with("filler_forbidden"));
        assert!(check_data_register("Great question. The answer is 4.")
            .unwrap_err()
            .starts_with("filler_forbidden"));
    }

    #[test]
    fn solicit_without_next_refuses_by_name() {
        let kind = ResponseKind {
            name: "bad_solicit",
            acts: &[Act::Inform, Act::Solicit],
            guard: Guard::any(),
            template: "{answer} {next}",
        };
        let envelope = Envelope::rows(None, Basis::Declared, vec![row("answer", "The coffee is $4.")]);
        assert!(render_kind(&kind, &envelope)
            .unwrap_err()
            .starts_with("solicit_without_next"));
    }

    #[test]
    fn guidance_obeys_data_register_limits_and_rejects_filler_or_contractions() {
        let envelope = Envelope::rows(
            Some("doc.md".into()),
            Basis::Attested {
                source: "doc.md".into(),
                line: 1,
            },
            vec![row("answer", "The value is 4.")],
        );
        let ctx = ResponseContext {
            intent: Intent::Question,
            status: Status::Ok,
            tier: ResponseTier::Observed,
            has_next: false,
            frame: Frame::Literal,
        };
        let response = render(&default_catalog(), &envelope, &ctx).expect("render");
        let with = response
            .clone()
            .with_guidance(
                vec!["Observed span doc.md:1: The value is 4.".to_string()],
                vec![
                    "What contradicts the value?".to_string(),
                    "Which span supports the value?".to_string(),
                ],
            )
            .expect("valid guidance");
        assert_eq!(with.insights.len(), 1);
        assert_eq!(with.suggested_follow_ups.len(), 2);
        assert!(
            response
                .clone()
                .with_guidance(vec!["I'm certainly correct.".to_string()], Vec::new())
                .is_err()
        );
        assert!(
            response
                .with_guidance(
                    vec!["a".to_string(), "b".to_string(), "c".to_string()],
                    Vec::new()
                )
                .is_err()
        );
    }

    #[test]
    fn default_catalog_renders_deterministically_in_data_register() {
        let catalog = default_catalog();
        let envelope = Envelope::rows(
            Some("menu.md".into()),
            Basis::Attested {
                source: "menu.md".into(),
                line: 2,
            },
            vec![row("answer", "The coffee is $4.00.")],
        );
        let ctx = ResponseContext {
            intent: Intent::Question,
            status: Status::Ok,
            tier: ResponseTier::Observed,
            has_next: false,
            frame: Frame::Literal,
        };
        let a = render(&catalog, &envelope, &ctx).expect("render");
        let b = render(&catalog, &envelope, &ctx).expect("render");
        assert_eq!(a, b);
        assert_eq!(a.acts, vec![Act::Inform]);
        assert_eq!(a.text, "The coffee is $4.00.");
        assert_eq!(a.cited, vec![envelope.source.clone()]);

        let refused = Envelope::refused(
            None,
            Basis::None,
            "missing_target",
            "No document is named.",
            Next::command("Run rheo ask @doc.md <question>."),
        );
        let rctx = ResponseContext {
            intent: Intent::Question,
            status: Status::Refused,
            tier: ResponseTier::Unknown,
            has_next: true,
            frame: Frame::Literal,
        };
        let r = render(&catalog, &refused, &rctx).expect("refuse render");
        assert_eq!(r.acts, vec![Act::Refuse]);
        assert!(r.text.contains("Refused:"));
        assert!(r.text.contains("Run rheo ask @doc.md <question>."));
    }
}
