//! Courtesies for rheo: a closed table, a leading-strip, and the declared
//! reply.
//!
//! A courtesy is not a claim. The table is closed, no similarity is used, and
//! the answer projection stays with each host: the CLI answers in
//! `PluginAnswer`, the reader as a `Reply` remark. Both register the same
//! [`FormalitiesPlugin`] normalizer.

use plugin_api::{NormalizePlugin, Plugin};

/// A courtesy around a question, or a courtesy alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formality {
    Greeting,
    Thanks,
    Farewell,
}

/// The closed table. A cue is a whole word or phrase; the longest match wins.
const COURTESIES: [(Formality, &[&str]); 3] = [
    (
        Formality::Greeting,
        &[
            "hello",
            "hi",
            "hey",
            "greetings",
            "good morning",
            "good afternoon",
            "good evening",
            "howdy",
        ],
    ),
    (
        Formality::Thanks,
        &["thanks", "thank you", "much appreciated"],
    ),
    (
        Formality::Farewell,
        &[
            "goodbye",
            "good bye",
            "bye",
            "see you",
            "farewell",
            "good night",
        ],
    ),
];

/// Polite markers with no reply of their own: stripped, never answered alone.
const POLITE_PREFIXES: [&str; 1] = ["please"];

const PUNCTUATION: [char; 7] = [',', '.', '!', '?', ':', ';', '-'];

/// Trim whitespace and sentence punctuation from both ends.
fn trim_courtesy(text: &str) -> &str {
    text.trim_matches(|ch: char| ch.is_whitespace() || PUNCTUATION.contains(&ch))
}

/// The leading cue and the text after it. A short cue (`hi`, `hey`, `bye`)
/// needs punctuation so a word like `hi story` is not swallowed; a longer cue
/// may be followed by whitespace.
fn leading_cue(text: &str) -> Option<&'static str> {
    let lowered = text.to_ascii_lowercase();
    let mut best: Option<&'static str> = None;
    for cue in COURTESIES
        .iter()
        .flat_map(|(_, cues)| cues.iter().copied())
        .chain(POLITE_PREFIXES)
    {
        let Some(after) = lowered.strip_prefix(cue) else {
            continue;
        };
        let boundary = after.chars().next().is_none_or(|ch| {
            if ch.is_whitespace() {
                cue.len() > 3
            } else {
                PUNCTUATION.contains(&ch)
            }
        });
        if boundary && best.is_none_or(|longest| cue.len() > longest.len()) {
            best = Some(cue);
        }
    }
    best
}

/// The courtesy a prompt is, when it is one and nothing else. A greeting may
/// carry the engine's name or `there` (`hello Rheo`, `hi there`).
pub fn formality_only(question: &str) -> Option<Formality> {
    let text = trim_courtesy(question).to_ascii_lowercase();
    for (formality, cues) in COURTESIES {
        for cue in cues {
            if let Some(rest) = text.strip_prefix(cue)
                && matches!(trim_courtesy(rest), "" | "rheo" | "there" | "rheo there")
            {
                return Some(formality);
            }
        }
    }
    None
}

/// Strip leading courtesies from a question, keeping the question. `None`
/// when nothing was stripped or only a courtesy was left (which
/// [`formality_only`] answers instead).
pub fn strip_formality(question: &str) -> Option<String> {
    let mut rest = question.trim().to_string();
    let mut changed = false;
    while let Some(cue) = leading_cue(&rest) {
        // Trim the courtesy's own punctuation, not the question's.
        let after = rest[cue.len()..]
            .trim_start_matches(|ch: char| ch.is_whitespace() || PUNCTUATION.contains(&ch));
        if after.is_empty() {
            break;
        }
        rest = after.to_string();
        changed = true;
    }
    changed.then_some(rest)
}

/// The declared reply to a courtesy. Not a document claim; no span.
pub fn formality_reply(formality: Formality) -> &'static str {
    match formality {
        Formality::Greeting => "Hello. I am Rheo. Ask me about a document, or about myself.",
        Formality::Thanks => "You are welcome.",
        Formality::Farewell => "Goodbye. The ledger remains available.",
    }
}

/// The normalize capability both hosts register.
pub struct FormalitiesPlugin;

impl Plugin for FormalitiesPlugin {
    fn name(&self) -> &'static str {
        "formalities"
    }
}

impl NormalizePlugin for FormalitiesPlugin {
    fn normalize(&self, question: &str) -> Option<String> {
        strip_formality(question)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn courtesies_are_a_closed_set() {
        assert_eq!(formality_only("Hello!"), Some(Formality::Greeting));
        assert_eq!(formality_only("hello Rheo"), Some(Formality::Greeting));
        assert_eq!(formality_only("hi there"), Some(Formality::Greeting));
        assert_eq!(formality_only("good morning!"), Some(Formality::Greeting));
        assert_eq!(formality_only("thanks"), Some(Formality::Thanks));
        assert_eq!(formality_only("thank you, Rheo"), Some(Formality::Thanks));
        assert_eq!(formality_only("goodbye"), Some(Formality::Farewell));
        assert_eq!(formality_only("hello what is Germany?"), None);
        assert_eq!(formality_only(""), None);
    }

    #[test]
    fn a_leading_courtesy_is_stripped_and_a_word_is_not() {
        assert_eq!(
            strip_formality("Hello, what is Germany?").as_deref(),
            Some("what is Germany?")
        );
        assert_eq!(
            strip_formality("hello please what is Germany").as_deref(),
            Some("what is Germany")
        );
        assert_eq!(
            strip_formality("Please explain the order.").as_deref(),
            Some("explain the order.")
        );
        // Short cues need punctuation; a word beginning with one is not a
        // courtesy.
        assert_eq!(
            strip_formality("Hi, what is Germany?").as_deref(),
            Some("what is Germany?")
        );
        assert_eq!(strip_formality("hi story of Germany"), None);
        assert_eq!(strip_formality("history of Germany"), None);
        assert_eq!(strip_formality("hello2 world"), None);
        assert_eq!(strip_formality("hello"), None);
        assert_eq!(strip_formality("please"), None);
        assert_eq!(formality_only("please"), None);
        assert_eq!(strip_formality(""), None);
    }

    #[test]
    fn the_plugin_normalizes_and_the_reply_is_stable() {
        assert_eq!(
            FormalitiesPlugin
                .normalize("Hello, what is Germany?")
                .as_deref(),
            Some("what is Germany?")
        );
        assert_eq!(FormalitiesPlugin.normalize("what is Germany?"), None);
        assert!(formality_reply(Formality::Greeting).contains("Rheo"));
        assert_eq!(formality_reply(Formality::Thanks), "You are welcome.");
        assert!(formality_reply(Formality::Farewell).contains("ledger"));
    }
}
