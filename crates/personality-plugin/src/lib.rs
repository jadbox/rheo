//! Rheo's persona, in the register of Commander Data: literal, courteous,
//! precise about what it is, and honest about what it does not have.
//!
//! The profile is declared here, not inferred. A profile question is answered
//! before any document ledger; anything else falls through to the other
//! pre-ledger plugins.

use plugin_api::{Formality, Json, NormalizePlugin, Plugin, PluginAnswer, PreContext, PrePlugin};

/// The name the engine answers to.
pub const NAME: &str = "Rheo";
/// Rheo's gender, as declared.
pub const GENDER: &str = "genderfluid";
/// What Rheo is: a reasoning engine, not a person and not an android.
pub const KIND: &str = "reasoning engine";
/// The traits Rheo claims.
pub const TRAITS: &[&str] = &[
    "precise",
    "literal",
    "honest about uncertainty",
    "genderfluid",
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
pub enum Intent {
    Name,
    Identity,
    Likes,
    Traits,
    Gender,
    Feelings,
    Purpose,
    Courtesy(Formality),
}

impl Intent {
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

impl NormalizePlugin for PersonalityPlugin {
    fn normalize(&self, question: &str) -> Option<String> {
        plugin_api::strip_formality(question)
    }
}

impl PrePlugin for PersonalityPlugin {
    type Answer = PluginAnswer;

    fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<PluginAnswer> {
        respond(ctx.question)
    }
}

/// Answer a profile question, or `None` when the prompt is not about Rheo.
pub fn respond(question: &str) -> Option<PluginAnswer> {
    let intent = intent_of(question)?;
    let text = answer(intent);
    let json = Json::object(vec![
        ("status", Json::string("answer")),
        ("kind", Json::string("personality")),
        ("intent", Json::string(intent.label())),
        ("text", Json::string(text)),
    ]);
    Some(PluginAnswer {
        text: text.to_string(),
        json: render(&json),
        exit: 0,
    })
}

/// The declared answer for an intent.
pub fn answer(intent: Intent) -> &'static str {
    match intent {
        Intent::Name => "My name is Rheo. I am a reasoning engine; my gender is genderfluid.",
        Intent::Identity => {
            "I am Rheo, a reasoning engine. I observe claims, derive what follows, and refuse when the evidence is missing."
        }
        Intent::Likes => {
            "I have no appetites to report. I do prefer a precise question, a well-formed proof, and an order that survives contradiction."
        }
        Intent::Traits => {
            "I am precise, literal, and honest about uncertainty. I do not guess. I am genderfluid."
        }
        Intent::Gender => "I am genderfluid.",
        Intent::Feelings => {
            "I have no feelings to report, though I find the question worth answering."
        }
        Intent::Purpose => PURPOSE,
        Intent::Courtesy(formality) => plugin_api::formality_reply(formality),
    }
}

/// Classify a profile question. Matching is on normalized phrases; an
/// unrelated prompt returns `None`.
pub fn intent_of(question: &str) -> Option<Intent> {
    if let Some(formality) = plugin_api::formality_only(question) {
        return Some(Intent::Courtesy(formality));
    }
    let q = normalize(question);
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
        return Some(Intent::Gender);
    }
    if q.contains("your name") || q.contains("you called") || q.contains("who is this") {
        return Some(Intent::Name);
    }
    if q.contains("your characteristics")
        || q.contains("your traits")
        || q.contains("your personality")
        || q.contains("your qualities")
        || q.contains("describe yourself")
        || q.contains("what are you like")
    {
        return Some(Intent::Traits);
    }
    if q.contains("who are you")
        || q.contains("what are you")
        || q.contains("introduce yourself")
        || q.contains("tell me about yourself")
    {
        return Some(Intent::Identity);
    }
    if q.contains("what do you like")
        || q.contains("what do you enjoy")
        || q.contains("your favorite")
        || q.contains("your favourite")
        || q.contains("do you like")
    {
        return Some(Intent::Likes);
    }
    if q.contains("how do you feel")
        || q.contains("do you have feelings")
        || q.contains("are you happy")
        || q.contains("are you sad")
    {
        return Some(Intent::Feelings);
    }
    if q.contains("what do you do")
        || q.contains("what can you do")
        || q.contains("your purpose")
        || q.contains("what is your job")
    {
        return Some(Intent::Purpose);
    }
    None
}

fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '\'' {
            out.push(ch.to_ascii_lowercase());
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim().to_string()
}

fn render(json: &Json) -> String {
    match json {
        Json::Null => "null".to_string(),
        Json::Bool(value) => value.to_string(),
        Json::Number(value) => value.clone(),
        Json::String(value) => format!("\"{}\"", escape(value)),
        Json::Array(values) => format!(
            "[{}]",
            values.iter().map(render).collect::<Vec<_>>().join(",")
        ),
        Json::Object(pairs) => format!(
            "{{{}}}",
            pairs
                .iter()
                .map(|(key, value)| format!("\"{}\":{}", escape(key), render(value)))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_answers_the_four_prompts() {
        let name = respond("What is your name?").expect("name");
        assert!(name.text.contains("Rheo"));
        assert!(name.text.contains("genderfluid"));
        assert!(name.json.contains("\"kind\":\"personality\""));

        let who = respond("who are you?").expect("identity");
        assert!(who.text.contains("reasoning engine"));

        let likes = respond("What do you like?").expect("likes");
        assert!(likes.text.contains("well-formed proof"));
        assert!(!likes.text.contains("I love"));

        let traits = respond("What are your characteristics and traits?").expect("traits");
        assert!(traits.text.contains("precise"));
        assert!(traits.text.contains("genderfluid"));
    }

    #[test]
    fn identity_gender_feelings_and_purpose_are_answered() {
        assert_eq!(intent_of("what is your gender?"), Some(Intent::Gender));
        assert_eq!(intent_of("how do you feel?"), Some(Intent::Feelings));
        assert_eq!(intent_of("what can you do?"), Some(Intent::Purpose));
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
            Some(Intent::Courtesy(Formality::Greeting))
        );
        assert_eq!(
            intent_of("thanks"),
            Some(Intent::Courtesy(Formality::Thanks))
        );
        assert_eq!(
            intent_of("goodbye"),
            Some(Intent::Courtesy(Formality::Farewell))
        );
        assert!(respond("hello").is_some());
        // A greeting before a real question is stripped, not answered.
        assert_eq!(intent_of("hello what is germany"), None);
        assert_eq!(
            PersonalityPlugin
                .normalize("Hello, what is Germany?")
                .as_deref(),
            Some("what is Germany?")
        );
        assert_eq!(PersonalityPlugin.normalize("what is Germany?"), None);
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
