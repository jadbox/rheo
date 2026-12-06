//! Phase 11.6: frozen prompt × context corpus for `rheo-persona`.
//!
//! Pins expected kind, acts, cited bases, `next`, and verifies that a seeded
//! filler word and a seeded uncited claim both fail by name.

use rheo_effect::response::frames::service_catalog;
use rheo_effect::response::render::{check_data_register, render, validate_template};
use rheo_effect::response::{Frame, ResponseContext, default_catalog};
use rheo_effect::{Act, Basis, Envelope, Intent, Next, ResponseTier, Stance, Status, row};

#[test]
fn frozen_personality_corpus_passes_every_row_and_falsifier() {
    let catalog = default_catalog();

    // 1. Profile
    let profile_env = Envelope::rows(
        None,
        Basis::Declared,
        vec![row("answer", "My name is Rheo. I am a reasoning engine.")],
    );
    let profile_ctx = ResponseContext {
        intent: Intent::Profile,
        status: Status::Ok,
        tier: ResponseTier::Declared,
        has_next: false,
        frame: Frame::Literal,
    };
    assert_eq!(catalog.select(&profile_ctx).unwrap().name, "profile");
    let r = render(&catalog, &profile_env, &profile_ctx).expect("profile");
    assert_eq!(r.acts, vec![Act::Inform]);
    assert_eq!(r.cited, vec![Basis::Declared]);

    // 2. Literal lookup
    let lookup_basis = Basis::Attested {
        source: "menu.md".into(),
        line: 2,
    };
    let lookup_env = Envelope::rows(
        Some("menu.md".into()),
        lookup_basis.clone(),
        vec![row("answer", "The coffee is $4.00.")],
    );
    let lookup_ctx = ResponseContext {
        intent: Intent::Question,
        status: Status::Ok,
        tier: ResponseTier::Observed,
        has_next: false,
        frame: Frame::Literal,
    };
    assert_eq!(catalog.select(&lookup_ctx).unwrap().name, "answer");
    let r = render(&catalog, &lookup_env, &lookup_ctx).expect("lookup");
    assert_eq!(r.acts, vec![Act::Inform]);
    assert_eq!(r.cited, vec![lookup_basis.clone()]);
    assert!(r.next.is_empty());

    // 3. Inference
    let inf_ctx = ResponseContext {
        intent: Intent::Question,
        status: Status::Ok,
        tier: ResponseTier::Inferred,
        has_next: false,
        frame: Frame::Document,
    };
    assert_eq!(catalog.select(&inf_ctx).unwrap().name, "inference");
    let r = render(&catalog, &lookup_env, &inf_ctx).expect("inference");
    assert_eq!(r.acts, vec![Act::Derive]);
    assert!(r.text.starts_with("Inferred:"));

    // 4. Refusal
    let ref_env = Envelope::refused(
        None,
        Basis::None,
        "missing_target",
        "No document is named.",
        Next::command("Run rheo ask @doc.md <question>."),
    );
    let ref_ctx = ResponseContext {
        intent: Intent::Question,
        status: Status::Refused,
        tier: ResponseTier::Unknown,
        has_next: true,
        frame: Frame::Repair,
    };
    assert_eq!(catalog.select(&ref_ctx).unwrap().name, "refuse");
    let r = render(&catalog, &ref_env, &ref_ctx).expect("refuse");
    assert_eq!(r.acts, vec![Act::Refuse]);
    assert_eq!(r.next, vec!["Run rheo ask @doc.md <question>."]);

    // 5. Ambiguity / Clarify
    let mut clar_env = Envelope::rows(None, Basis::None, Vec::new()).with_status(Status::Unknown);
    clar_env.reason_code = "clarify".into();
    clar_env.reason = "Two documents match.".into();
    clar_env.next = vec!["Select docs/a.md or docs/b.md.".into()];
    let clar_ctx = ResponseContext {
        intent: Intent::Question,
        status: Status::Unknown,
        tier: ResponseTier::Unknown,
        has_next: true,
        frame: Frame::Document,
    };
    assert_eq!(catalog.select(&clar_ctx).unwrap().name, "clarify");
    let r = render(&catalog, &clar_env, &clar_ctx).expect("clarify");
    assert_eq!(r.acts, vec![Act::Clarify, Act::Solicit]);
    assert_eq!(r.next, vec!["Select docs/a.md or docs/b.md."]);

    // 6. Service frame with Cordial stance
    let mut svc_env = lookup_env.clone();
    svc_env.next = vec!["Would you like one?".into()];
    let svc_ctx = ResponseContext {
        intent: Intent::Question,
        status: Status::Ok,
        tier: ResponseTier::Observed,
        has_next: true,
        frame: Frame::Service,
    };
    let svc = render(&service_catalog(Stance::Cordial), &svc_env, &svc_ctx).expect("service");
    assert_eq!(
        svc.acts,
        vec![Act::Inform, Act::Evaluate(Stance::Cordial), Act::Solicit]
    );
    assert_eq!(svc.cited, vec![lookup_basis]);

    // 7. Seeded falsifiers fail by name.
    assert!(check_data_register("Sorry, I can't answer.").is_err());
    assert!(validate_template("The price is $5 {answer}").is_err());
}
