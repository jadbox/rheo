//! The state lexicon: surface predicates project to a canonical state, and one
//! existence state that every positive assertion presupposes.
//!
//! The engine knows states, polarity, antonymy, and time. It never knows what
//! "die", "marry", or "work" mean: those facts live here as data, not as a
//! branch in the consistency engine. A result state is its participle when that
//! is a reversible adjective, and an explicit entry only for suppletive or
//! phrasal forms.

use crate::wordnet::WordNet;

/// The one state every positive assertion presupposes: the subject exists.
pub const EXISTENCE: &str = "alive";

/// The terminal state: once entered, existence ends and cannot restart.
pub const TERMINAL: &str = "dead";

pub fn is_terminal(state: &str) -> bool {
    state == TERMINAL
}

/// Who the result state belongs to. An event whose result lands on the *object*
/// (`Bob killed Mary` → Mary is dead) is never projected onto the subject; a
/// passive (`Mary was killed`) or an intransitive (`Mary died`) makes the
/// subject the undergoer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Subject,
    Object,
}

pub struct Projection {
    pub state: String,
    pub role: Role,
}

/// Project a predicate (inflected verb + object head) to its result state.
/// Order: phrasal, then suppletive verb, then the participle-as-adjective.
pub fn project(verb: &str, object: &str, wordnet: &WordNet) -> Option<Projection> {
    let lemma = wordnet.inflected_lemma(verb);
    let head = object.split_whitespace().next().unwrap_or("");
    if let Some(state) = phrasal(&lemma, head) {
        return Some(Projection {
            state: state.to_string(),
            role: Role::Subject,
        });
    }
    if let Some((state, role)) = suppletive(&lemma) {
        return Some(Projection {
            state: state.to_string(),
            role,
        });
    }
    // The participle is its own result when it names a reversible adjective
    // (`married`, `divorced`, `closed`). The role is decided by the caller from
    // transitivity and voice.
    for form in crate::cues::forms(&lemma) {
        if wordnet.antonym_of(&form).is_some() {
            return Some(Projection {
                state: form,
                role: Role::Object,
            });
        }
    }
    None
}

/// The pre-state of a result: its canonical WordNet antonym (`married` →
/// `single`, `dead` → `alive`). A result may have several antonyms; the first
/// is the canonical "before" state the event ends and requires.
pub fn pre_state(state: &str, wordnet: &WordNet) -> Option<String> {
    wordnet
        .antonym_of(state)
        .and_then(|antonyms| antonyms.iter().next().cloned())
}

fn phrasal(lemma: &str, head: &str) -> Option<&'static str> {
    match (lemma, head) {
        ("have", "job") | ("have", "work") | ("get", "job") | ("find", "job") => Some("employed"),
        ("lose", "job") => Some("unemployed"),
        _ => None,
    }
}

fn suppletive(lemma: &str) -> Option<(&'static str, Role)> {
    match lemma {
        "die" | "perish" => Some(("dead", Role::Subject)),
        "work" => Some(("employed", Role::Subject)),
        "kill" | "murder" | "drown" => Some(("dead", Role::Object)),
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
        assert!(is_terminal("dead"));
        assert!(!is_terminal("married"));
    }

    #[test]
    fn a_death_verb_projects_to_the_subject_but_kill_to_the_object() {
        assert_eq!(suppletive("die"), Some(("dead", Role::Subject)));
        assert_eq!(suppletive("perish"), Some(("dead", Role::Subject)));
        assert_eq!(suppletive("work"), Some(("employed", Role::Subject)));
        assert_eq!(suppletive("kill"), Some(("dead", Role::Object)));
    }

    #[test]
    fn a_verb_projects_to_its_result_and_pre_state() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let projection = project("die", "", &wordnet).expect("die");
        assert_eq!(projection.state, "dead");
        assert_eq!(projection.role, Role::Subject);
        assert_eq!(pre_state("dead", &wordnet).as_deref(), Some("alive"));
        assert!(project("dance", "a jig", &wordnet).is_none());
    }
}
