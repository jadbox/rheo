//! Declared event kinds for the no-profile path.
//!
//! A predicate is schema-defined (`0002`). The reader used to take every
//! WordNet verb as a kind: a novel produced 640 kinds for 1,432 events, 390 of
//! them singletons, and `out`, `back`, `up`, `house`, `time` became predicates.
//! The declared set below is the default; `RHEO_KINDS=a,b` extends it for a
//! document that needs a domain verb.

use std::collections::BTreeSet;

/// Declared event and relation verbs. A verb here is a candidate kind; the gate
/// still admits only attested events.
pub const EVENT_KINDS: &[&str] = &[
    "say",
    "tell",
    "speak",
    "ask",
    "answer",
    "call",
    "cry",
    "shout",
    "whisper",
    "write",
    "read",
    "see",
    "look",
    "watch",
    "hear",
    "listen",
    "feel",
    "fear",
    "hope",
    "love",
    "hate",
    "want",
    "wish",
    "know",
    "think",
    "believe",
    "remember",
    "understand",
    "mean",
    "seem",
    "try",
    "need",
    "happen",
    "become",
    "remain",
    "die",
    "kill",
    "murder",
    "possess",
    "give",
    "take",
    "get",
    "bring",
    "keep",
    "hold",
    "move",
    "leave",
    "come",
    "go",
    "find",
    "make",
    "use",
    "employ",
    "help",
    "work",
    "stand",
    "sit",
    "walk",
    "run",
    "turn",
    "open",
    "close",
    "put",
    "send",
    "carry",
    "fight",
    "attack",
    "meet",
    "wait",
    "live",
    "follow",
    "lead",
    "show",
    "alive",
    "dead",
    "summarize",
    "explain",
    "mention",
    "discuss",
    "argue",
    "claim",
    "state",
    "report",
    "note",
    "reveal",
    "suggest",
    "admit",
    "deny",
    "agree",
    "refuse",
    "promise",
    "warn",
    // Technical and philosophical relations a document may state.
    "define",
    "describe",
    "represent",
    "contain",
    "include",
    "depend",
    "require",
    "form",
    "support",
    "relate",
    "connect",
    "produce",
    "generate",
    "create",
    "occur",
    "appear",
    "involve",
    "consist",
    "derive",
    "obtain",
    "identify",
    "achieve",
    "construct",
    "convert",
    "transform",
    "map",
];

/// How a kind behaves over the discourse order. `Event` is punctual; `State`
/// holds over an interval; `Process` has extent. The profile decides the caveat,
/// not a sentence repeated for every question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temporal {
    Event,
    State,
    Process,
}

pub fn temporal(kind: &str) -> Temporal {
    match kind {
        // States: attested where cited; a change is a separate fact.
        "alive" | "dead" | "remain" | "hold" | "own" | "contain" | "belong" | "know"
        | "believe" | "love" | "hate" | "fear" | "want" | "wish" => Temporal::State,
        // Processes: attested, but their extent is not stated.
        "depend" | "support" | "relate" | "connect" | "involve" | "consist" | "lead" | "follow" => {
            Temporal::Process
        }
        _ => Temporal::Event,
    }
}

impl Temporal {
    pub fn caveat(self) -> &'static str {
        match self {
            Temporal::Event => {
                "each row is an attested event at its page; persistence is a separate claim"
            }
            Temporal::State => {
                "each row is an attested state where cited; an unstated change is not excluded"
            }
            Temporal::Process => "each row is an attested process; its extent is not stated",
        }
    }
}

/// The declared kinds. A document may extend the set with `RHEO_KINDS`, and a
/// refusal names the extension.
pub fn default_kinds() -> BTreeSet<String> {
    EVENT_KINDS.iter().map(|kind| (*kind).to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_declared_and_small() {
        let kinds = default_kinds();
        assert!(kinds.contains("say"));
        assert!(kinds.contains("possess"));
        assert!(
            kinds.contains("represent"),
            "technical relations are included"
        );
        assert!(!kinds.contains("let"), "a discourse cue is not an event");
        assert!(!kinds.contains("out"), "a particle is not a kind");
        assert!(!kinds.contains("house"), "a noun is not a kind");
        assert!(kinds.len() < 200, "{}", kinds.len());
    }

    #[test]
    fn temporal_profiles_are_declared() {
        assert_eq!(temporal("kill"), Temporal::Event);
        assert_eq!(temporal("alive"), Temporal::State);
        assert_eq!(temporal("depend"), Temporal::Process);
        assert_eq!(temporal("unheard_of"), Temporal::Event, "default is event");
        assert!(Temporal::Event.caveat().contains("event"));
        assert!(Temporal::State.caveat().contains("state"));
        assert!(Temporal::Process.caveat().contains("process"));
    }
}
