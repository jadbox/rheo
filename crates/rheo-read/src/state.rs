//! The state lexicon: surface predicates project to a canonical state, and one
//! existence state that every positive assertion presupposes.
//!
//! The engine knows states, polarity, antonymy, and time. It never knows what
//! "die", "marry", or "work" mean: those facts live here as data, not as a
//! branch in the consistency engine. The result state of a predicate is its
//! participle when that is a reversible adjective, and an explicit entry only
//! for suppletive or phrasal forms.

use crate::wordnet::WordNet;

/// The one state every positive assertion presupposes: the subject exists.
pub const EXISTENCE: &str = "alive";

/// The terminal state: once entered, existence ends and cannot restart.
pub const TERMINAL: &str = "dead";

pub struct Projection {
    pub state: String,
    pub terminal: bool,
}

/// Project a predicate (inflected verb + object head) to its result state.
/// Order: phrasal, then suppletive verb, then the participle-as-adjective.
pub fn project(verb: &str, object: &str, wordnet: &WordNet) -> Option<Projection> {
    let lemma = wordnet.inflected_lemma(verb);
    let head = object.split_whitespace().next().unwrap_or("");
    if let Some(state) = phrasal(&lemma, head) {
        return Some(projection(state));
    }
    if let Some(state) = suppletive(&lemma) {
        return Some(projection(state));
    }
    // The participle is its own result when it names a reversible adjective:
    // any inflected form of the lemma (`married`, `divorced`, `closed`) that
    // is a WordNet adjective with an antonym.
    for form in crate::cues::forms(&lemma) {
        if wordnet.antonym_of(&form).is_some() {
            return Some(projection(&form));
        }
    }
    None
}

pub fn pre_state(state: &str, wordnet: &WordNet) -> Option<String> {
    wordnet
        .antonym_of(state)
        .and_then(|antonyms| antonyms.iter().next().cloned())
}

fn projection(state: &str) -> Projection {
    Projection {
        state: state.to_string(),
        terminal: state == TERMINAL,
    }
}

fn phrasal(lemma: &str, head: &str) -> Option<&'static str> {
    match (lemma, head) {
        ("have", "job") | ("have", "work") | ("get", "job") | ("find", "job") => Some("employed"),
        ("lose", "job") => Some("unemployed"),
        _ => None,
    }
}

fn suppletive(lemma: &str) -> Option<&'static str> {
    match lemma {
        "die" | "kill" | "murder" | "drown" | "perish" => Some("dead"),
        "work" => Some("employed"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_terminal_state_is_dead_and_existence_is_alive() {
        assert_eq!(EXISTENCE, "alive");
        assert_eq!(TERMINAL, "dead");
        assert!(projection("dead").terminal);
        assert!(!projection("married").terminal);
    }
}
