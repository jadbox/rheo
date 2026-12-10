//! Closed-class vocabulary: data, not branches.
//!
//! These are the words the grammar skips. A new word is a row; a new language
//! is a table, not a match arm. Only English is populated: WordNet, VerbNet,
//! and every cue in this crate are English, so a second language is a lexicon
//! bundle, not a word list.

/// Returns `true` when the token is an interrogative.
pub fn is_interrogative(token: &str) -> bool {
    INTERROGATIVES.contains(&token)
}

/// Returns `true` when the token is a determiner.
pub fn is_determiner(token: &str) -> bool {
    DETERMINERS.contains(&token)
}

/// Returns `true` when the token is a preposition.
pub fn is_preposition(token: &str) -> bool {
    PREPOSITIONS.contains(&token)
}

/// Returns `true` when the token is an auxiliary.
pub fn is_auxiliary(token: &str) -> bool {
    AUXILIARIES.contains(&token)
}

/// A personal or demonstrative pronoun that can head a subject. A pronoun is a
/// subject (`It is raining`), but not a definiendum: a definition needs a term,
/// so the copula reader admits a pronoun for a state/property/value only.
/// Returns `true` when `PRONOUNS` contains the token.
pub fn is_pronoun(token: &str) -> bool {
    PRONOUNS.contains(&token)
}

/// Everything the grammar may skip when it looks for a verb or a kind.
/// Returns `true` when `is_interrogative(token) || is_determiner(token) || is_preposition(token) || is_auxiliary(token)`.
pub fn is_function_word(token: &str) -> bool {
    is_interrogative(token) || is_determiner(token) || is_preposition(token) || is_auxiliary(token)
}

/// Wh-words, including the determiners that follow them (`how many`).
const INTERROGATIVES: &[&str] = &[
    "who", "whom", "whose", "what", "which", "how", "many", "much", "when", "where", "why",
];

/// Articles, demonstratives, and possessives used attributively.
const DETERMINERS: &[&str] = &[
    "the", "a", "an", "this", "that", "these", "those", "his", "her", "their", "its", "our", "my",
    "your",
];

/// Personal and demonstrative pronouns that can stand as a subject. `which`
/// is excluded: it is interrogative/relative, never a declarative subject.
/// `that` is admitted only as a bare demonstrative (`That is green`); the
/// relative/complement shape is owned by the relative-subject law.
const PRONOUNS: &[&str] = &[
    "i", "you", "he", "she", "it", "we", "they", "this", "that", "these", "those",
];

const PREPOSITIONS: &[&str] = &[
    "by", "of", "in", "on", "at", "to", "from", "with", "for", "into", "through",
];

const AUXILIARIES: &[&str] = &[
    "am", "is", "are", "was", "were", "be", "been", "being", "has", "have", "had", "do", "does",
    "did", "can", "will", "would", "could", "should", "may", "might", "must",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_classes_are_disjoint_from_content_words() {
        for word in ["who", "how", "many", "whose"] {
            assert!(is_interrogative(word), "{word}");
        }
        for word in ["the", "these", "their"] {
            assert!(is_determiner(word), "{word}");
        }
        for word in ["by", "with"] {
            assert!(is_preposition(word), "{word}");
        }
        for word in ["was", "did", "could"] {
            assert!(is_auxiliary(word), "{word}");
        }
        for word in ["possessed", "purify", "Arrakis", "ownership"] {
            assert!(!is_function_word(word), "{word}");
        }
    }
}
