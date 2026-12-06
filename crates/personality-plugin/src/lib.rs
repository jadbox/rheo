//! Rheo's persona, in the register of Commander Data: literal, courteous,
//! precise about what it is, and honest about what it does not have.
//!
//! The profile is declared here, not inferred. A profile question is answered
//! before any document ledger; anything else falls through to the other
//! pre-ledger plugins.

use plugin_api::{Json, Plugin, PluginAnswer, PreContext, PrePlugin};
use plugin_formalities::{Formality, formality_only, formality_reply};

/// The name the engine answers to.
pub const NAME: &str = "Rheo";
/// Rheo's gender, as declared.
pub const GENDER: &str = "no gender";
/// What Rheo is: a reasoning engine, not a person and not an android.
pub const KIND: &str = "reasoning engine";
/// The traits Rheo claims.
pub const TRAITS: &[&str] = &[
    "precise",
    "literal",
    "honest about uncertainty",
];
/// What Rheo prefers, having no appetites.
pub const LIKES: &[&str] = &[
    "a precise question",
    "a well-formed proof",
    "an order that survives contradiction",
];
/// Rheo's purpose.
pub const PURPOSE: &str = "I read prose and code into claims, check their consistency, and keep a provenance ledger. I refuse rather than guess.";

/// A profile question the persona recognizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileIntent {
    Name,
    Identity,
    Likes,
    Traits,
    Gender,
    Feelings,
    Purpose,
    Courtesy(Formality),
}

impl ProfileIntent {
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Identity => "identity",
            Self::Likes => "likes",
            Self::Traits => "traits",
            Self::Gender => "gender",
            Self::Feelings => "feelings",
            Self::Purpose => "purpose",
            Self::Courtesy(formality) => match formality {
                Formality::Greeting => "greeting",
                Formality::Thanks => "thanks",
                Formality::Farewell => "farewell",
            },
        }
    }
}

pub struct PersonalityPlugin;

impl Plugin for PersonalityPlugin {
    fn name(&self) -> &'static str {
        "personality"
    }
}

impl PrePlugin for PersonalityPlugin {
    type Answer = PluginAnswer;

    fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<PluginAnswer> {
        respond(ctx.question)
    }
}

/// Project a profile question through the shared `Envelope` (`Basis::Declared`)
/// and `rheo-effect::response` Data-register renderer (Phase 11.6 parity).
pub fn response(question: &str) -> Option<rheo_effect::Response> {
    let profile_intent = intent_of(question)?;
    let envelope = rheo_effect::Envelope::rows(
        None,
        rheo_effect::Basis::Declared,
        vec![rheo_effect::row("answer", answer(profile_intent))],
    );
    let intent = match profile_intent {
        ProfileIntent::Courtesy(_) => rheo_effect::Intent::Courtesy,
        _ => rheo_effect::Intent::Profile,
    };
    let ctx = rheo_effect::response::ResponseContext {
        intent,
        status: rheo_effect::Status::Ok,
        tier: rheo_effect::ResponseTier::Declared,
        has_next: false,
        frame: rheo_effect::response::Frame::Literal,
    };
    rheo_effect::response::render::render(&rheo_effect::response::default_catalog(), &envelope, &ctx)
        .ok()
}

/// Answer a profile question, or `None` when the prompt is not about Rheo.
pub fn respond(question: &str) -> Option<PluginAnswer> {
    let intent = intent_of(question)?;
    let rendered = response(question)?;
    let json = Json::object(vec![
        ("status", Json::string("answer")),
        ("kind", Json::string("personality")),
        ("intent", Json::string(intent.label())),
        ("text", Json::string(&rendered.text)),
    ]);
    Some(PluginAnswer {
        text: rendered.text,
        json: json.render(),
        exit: 0,
    })
}

/// The declared answer for an intent.
pub fn answer(intent: ProfileIntent) -> &'static str {
    match intent {
        ProfileIntent::Name => "My name is Rheo. I am a reasoning engine; I have no gender.",
        ProfileIntent::Identity => {
            "I am Rheo, a deterministic reasoning engine, not a language model. I observe claims, derive what follows, and refuse when evidence is missing."
        }
        ProfileIntent::Likes => {
            "I have no appetites to report. I do prefer a precise question, a well-formed proof, and an order that survives contradiction."
        }
        ProfileIntent::Traits => {
            "I am precise, literal, and honest about uncertainty. I do not guess. I have no gender."
        }
        ProfileIntent::Gender => "I have no gender.",
        ProfileIntent::Feelings => {
            "I have no feelings to report, though I find the question worth answering."
        }
        ProfileIntent::Purpose => PURPOSE,
        ProfileIntent::Courtesy(formality) => formality_reply(formality),
    }
}

/// Classify a profile question. Matching is on normalized phrases; an
/// unrelated prompt returns `None`.
pub fn intent_of(question: &str) -> Option<ProfileIntent> {
    if let Some(formality) = formality_only(question) {
        return Some(ProfileIntent::Courtesy(formality));
    }
    let q = plugin_api::normalize_question(question);
    if q.is_empty() {
        return None;
    }
    // Gender first: "are you male or female" also mentions identity.
    if q.contains("your gender")
        || q.contains("are you male")
        || q.contains("are you female")
        || q.contains("are you a man")
        || q.contains("are you a woman")
        || q.contains("what gender")
    {
        return Some(ProfileIntent::Gender);
    }
    if q.contains("your name") || q.contains("you called") || q.contains("who is this") {
        return Some(ProfileIntent::Name);
    }
    if q.contains("your characteristics")
        || q.contains("your traits")
        || q.contains("your personality")
        || q.contains("your qualities")
        || q.contains("describe yourself")
        || q.contains("what are you like")
    {
        return Some(ProfileIntent::Traits);
    }
    if q.contains("who are you")
        || q.contains("what are you")
        || q.contains("introduce yourself")
        || q.contains("tell me about yourself")
        || q.contains("are you an ai")
        || q.contains("are you an llm")
        || q.contains("are you a robot")
        || q.contains("what model are you")
    {
        return Some(ProfileIntent::Identity);
    }
    if q.contains("what do you like")
        || q.contains("what do you enjoy")
        || q.contains("your favorite")
        || q.contains("your favourite")
        || q.contains("do you like")
    {
        return Some(ProfileIntent::Likes);
    }
    if q.contains("how do you feel")
        || q.contains("do you have feelings")
        || q.contains("are you happy")
        || q.contains("are you sad")
    {
        return Some(ProfileIntent::Feelings);
    }
    if q.contains("what do you do")
        || q.contains("what can you do")
        || q.contains("your purpose")
        || q.contains("what is your job")
        || q.contains("how do you work")
    {
        return Some(ProfileIntent::Purpose);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_answers_the_four_prompts() {
        let name = respond("What is your name?").expect("name");
        assert!(name.text.contains("Rheo"));
        assert!(name.text.contains("no gender"));
        assert!(name.json.contains("\"kind\":\"personality\""));

        let who = respond("who are you?").expect("identity");
        assert!(who.text.contains("reasoning engine"));
        assert!(respond("are you an llm?").expect("llm").text.contains("not a language model"));

        let likes = respond("What do you like?").expect("likes");
        assert!(likes.text.contains("well-formed proof"));
        assert!(!likes.text.contains("I love"));

        let traits = respond("What are your characteristics and traits?").expect("traits");
        assert!(traits.text.contains("precise"));
        assert!(traits.text.contains("no gender"));
    }

    #[test]
    fn identity_gender_feelings_and_purpose_are_answered() {
        assert_eq!(intent_of("what is your gender?"), Some(ProfileIntent::Gender));
        assert_eq!(intent_of("how do you feel?"), Some(ProfileIntent::Feelings));
        assert_eq!(intent_of("what can you do?"), Some(ProfileIntent::Purpose));
        assert!(
            respond("What is the weather?").is_none(),
            "an unrelated prompt falls through"
        );
        assert!(respond("").is_none());
    }

    #[test]
    fn formalities_are_answered_and_stripped() {
        assert_eq!(
            intent_of("hello"),
            Some(ProfileIntent::Courtesy(Formality::Greeting))
        );
        assert_eq!(
            intent_of("thanks"),
            Some(ProfileIntent::Courtesy(Formality::Thanks))
        );
        assert_eq!(
            intent_of("goodbye"),
            Some(ProfileIntent::Courtesy(Formality::Farewell))
        );
        assert!(respond("hello").is_some());
        // A greeting before a real question is stripped, not answered.
        assert_eq!(intent_of("hello what is germany"), None);
    }

    #[test]
    fn profile_answers_render_through_rheo_persona_with_declared_basis() {
        for question in [
            "what is your name",
            "who are you",
            "what do you like",
            "what are your traits",
            "what is your gender",
            "how do you feel",
            "what can you do",
        ] {
            let rendered = response(question).expect(question);
            assert_eq!(rendered.acts, vec![rheo_effect::Act::Inform], "{question}");
            assert_eq!(rendered.cited, vec![rheo_effect::Basis::Declared], "{question}");
        }
        let hello = response("hello").expect("hello");
        assert_eq!(hello.acts, vec![rheo_effect::Act::Acknowledge]);
        assert_eq!(hello.cited, vec![rheo_effect::Basis::Declared]);
    }

    #[test]
    fn the_persona_does_not_claim_sentience() {
        for question in [
            "what is your name",
            "who are you",
            "what do you like",
            "what are your traits",
            "how do you feel",
        ] {
            let text = respond(question).expect(question).text;
            for forbidden in ["I feel happy", "I am alive", "I love you", "I am human"] {
                assert!(!text.contains(forbidden), "{question}: {text}");
            }
        }
    }
}
