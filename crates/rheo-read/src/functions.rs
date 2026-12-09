//! Functional relations: a definite relational subject has one value.
//!
//! `the capital of Australia` names one capital, so `is Sydney` and
//! `is Canberra` cannot both hold. The relation noun is not declared here; it
//! is derived from the document's own statement of uniqueness:
//!
//! > Each country has one capital.
//! > Each function has one return type.
//!
//! The interval law is the other half: a relation may change over time, so
//! facts with explicit years are compared only when the years overlap.

use crate::reader;
use std::collections::BTreeSet;

/// The relation noun in `the <noun> of <entity>`, with the article already
/// stripped by the caller's normalization.
pub fn relation_noun(subject: &str) -> Option<&str> {
    let rest = subject.strip_prefix("the ").unwrap_or(subject);
    let (noun, entity) = rest.split_once(" of ")?;
    (!entity.trim().is_empty()).then_some(noun.trim())
}

/// Whether `subject` names a relation the document declared functional.
/// Returns `true` when `relation_noun(subject).is_some_and(|noun| functional.contains(noun))`.
pub fn functional_subject(subject: &str, functional: &BTreeSet<String>) -> bool {
    relation_noun(subject).is_some_and(|noun| functional.contains(noun))
}

/// Derive functional relation nouns from uniqueness statements.
pub fn discover(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for page in reader::pages(text) {
        for sentence in reader::sentences(&page.text) {
            let flat = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
            let flat = flat.trim_end_matches(['.', ';', '!', '?']).to_lowercase();
            for marker in [" has one ", " has a single ", " has exactly one "] {
                let Some(index) = flat.find(marker) else {
                    continue;
                };
                let before = &flat[..index];
                if !["each ", "every ", "a ", "an "]
                    .iter()
                    .any(|prefix| before.starts_with(prefix))
                {
                    continue;
                }
                let noun = flat[index + marker.len()..].trim();
                if !noun.is_empty()
                    && noun
                        .chars()
                        .all(|ch| ch.is_alphabetic() || ch == ' ' || ch == '-')
                {
                    out.insert(noun.to_string());
                }
            }
            if let Some(rest) = flat.strip_prefix("the ")
                && let Some((noun, tail)) = rest.split_once(" of ")
                && tail.ends_with(" is unique")
            {
                out.insert(noun.trim().to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniqueness_statements_derive_the_functional_set() {
        let text =
            "=== page 1 ===\nEach country has one capital.\nEach function has one return type.\n";
        let set = discover(text);
        assert!(set.contains("capital"), "{set:?}");
        assert!(set.contains("return type"), "{set:?}");
        assert!(functional_subject("capital of australia", &set));
        assert!(functional_subject("the return type of strlen", &set));
        assert!(!functional_subject("friend of alice", &set));
        assert!(!functional_subject("capital", &set));
    }

    #[test]
    fn a_statement_without_a_uniqueness_cue_derives_nothing() {
        assert!(discover("=== page 1 ===\nThe door is open.\n").is_empty());
    }
}
