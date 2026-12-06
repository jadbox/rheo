//! Phase 11.5 (decision 0201): pragmatic frames (`Literal`, `Service`,
//! `Document`, `Repair`) and the coffee fixture.
//!
//! `Solicit` is legal only with a non-empty `Next`; `Evaluate(Stance)` is
//! admitted only when a host policy explicitly declares a non-neutral stance,
//! and is tagged as `Act::Evaluate(Stance)` — never evidence, never in `cited`.

use super::catalog::{Frame, Guard, IntentMatch, ResponseCatalog, ResponseKind, default_catalog};
use crate::{Act, Intent, ResponseTier, Stance, Status};

const NON_PERSONA: &[Intent] = &[Intent::Profile, Intent::Courtesy];

/// A service-frame catalog: `Frame::Service` with `has_next == true` carries
/// `Solicit` (and `Evaluate(Stance::Cordial)` only when explicitly declared by
/// the host). `Frame::Literal`, `Document`, and `Repair` keep the default
/// Data-register rows.
pub fn service_catalog(stance: Stance) -> ResponseCatalog {
    let mut rows: Vec<ResponseKind> = default_catalog()
        .rows()
        .iter()
        .copied()
        .filter(|row| row.name != "answer_with_next")
        .collect();
    let service_acts: &'static [Act] = match stance {
        Stance::Neutral => &[Act::Inform, Act::Solicit],
        Stance::Cordial => &[Act::Inform, Act::Evaluate(Stance::Cordial), Act::Solicit],
    };
    rows.push(ResponseKind {
        name: "service_answer_with_next",
        acts: service_acts,
        guard: Guard {
            intent: IntentMatch::Not(NON_PERSONA),
            status: Some(Status::Ok),
            tier: Some(ResponseTier::Observed),
            has_next: Some(true),
            frame: Some(Frame::Service),
        },
        template: "{answer} {next}",
    });
    for frame in [Frame::Literal, Frame::Document, Frame::Repair] {
        rows.push(ResponseKind {
            name: match frame {
                Frame::Literal => "literal_answer_with_next",
                Frame::Document => "document_answer_with_next",
                Frame::Repair => "repair_answer_with_next",
                Frame::Service => unreachable!(),
            },
            acts: &[Act::Inform, Act::Solicit],
            guard: Guard {
                intent: IntentMatch::Not(NON_PERSONA),
                status: Some(Status::Ok),
                tier: Some(ResponseTier::Observed),
                has_next: Some(true),
                frame: Some(frame),
            },
            template: "{answer} {next}",
        });
    }
    ResponseCatalog::new(rows).expect("service catalog guards are pairwise disjoint")
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::catalog::ResponseContext;
    use super::super::render::{render, render_kind};
    use crate::{Basis, Envelope, row};

    #[test]
    fn coffee_fixture_literal_vs_service_vs_cordial_stance() {
        let menu_basis = Basis::Attested {
            source: "menu.md".into(),
            line: 1,
        };
        // 1. Literal default: Inform only, no solicitation, no stance.
        let literal_env = Envelope::rows(
            Some("menu.md".into()),
            menu_basis.clone(),
            vec![row("answer", "The coffee is $4.00.")],
        );
        let literal_ctx = ResponseContext {
            intent: Intent::Question,
            status: Status::Ok,
            tier: ResponseTier::Observed,
            has_next: false,
            frame: Frame::Literal,
        };
        let literal = render(&default_catalog(), &literal_env, &literal_ctx).expect("literal");
        assert_eq!(literal.acts, vec![Act::Inform]);
        assert_eq!(literal.text, "The coffee is $4.00.");

        // 2. Service frame with concrete Next: Inform + Solicit.
        let mut service_env = literal_env.clone();
        service_env.next = vec!["Would you like one?".into()];
        let service_ctx = ResponseContext {
            intent: Intent::Question,
            status: Status::Ok,
            tier: ResponseTier::Observed,
            has_next: true,
            frame: Frame::Service,
        };
        let neutral = render(&service_catalog(Stance::Neutral), &service_env, &service_ctx)
            .expect("service neutral");
        assert_eq!(neutral.acts, vec![Act::Inform, Act::Solicit]);
        assert_eq!(neutral.text, "The coffee is $4.00. Would you like one?");

        // 3. Service frame with declared Cordial stance: tagged, never in `cited`.
        let cordial = render(&service_catalog(Stance::Cordial), &service_env, &service_ctx)
            .expect("service cordial");
        assert_eq!(
            cordial.acts,
            vec![Act::Inform, Act::Evaluate(Stance::Cordial), Act::Solicit]
        );
        assert_eq!(cordial.cited, vec![menu_basis]);

        // 4. Solicitation without Next refuses by name.
        let cat = service_catalog(Stance::Neutral);
        let kind = cat.select(&service_ctx).expect("kind");
        assert!(
            render_kind(kind, &literal_env)
                .unwrap_err()
                .starts_with("solicit_without_next")
        );
    }
}
