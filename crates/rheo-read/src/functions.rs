//! Functional relations: a definite relational subject has one value.
//!
//! `the capital of Australia` names one capital, so `is Sydney` and
//! `is Canberra` cannot both hold. The relation noun is declared, not guessed:
//! `the friend of Alice` is not in the set, so two friends are possible.
//!
//! The set is the lexical half; the interval law is the other half. A relation
//! may change over time, so facts with explicit years are compared only when
//! the years overlap (the consistency engine applies that rule).

/// Relation nouns that are functional for one entity.
pub const FUNCTIONAL: &[&str] = &[
    "capital",
    "capital city",
    "currency",
    "population",
    "area",
    "height",
    "width",
    "length",
    "depth",
    "weight",
    "mass",
    "author",
    "president",
    "prime minister",
    "birthplace",
    "date of birth",
    "headquarters",
    "seat",
    "anthem",
    "flag",
    "official language",
    "language",
];

/// Whether the subject is `the <functional noun> of <entity>`.
pub fn functional_subject(subject: &str) -> bool {
    // The reader normalizes away a leading article, so accept both forms.
    let rest = subject.strip_prefix("the ").unwrap_or(subject);
    let Some((noun, entity)) = rest.split_once(" of ") else {
        return false;
    };
    !entity.trim().is_empty() && FUNCTIONAL.contains(&noun.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_declared_functional_relation_is_recognized() {
        assert!(functional_subject("the capital of australia"));
        assert!(functional_subject("capital of australia"));
        assert!(functional_subject("the official language of canada"));
        assert!(!functional_subject("the friend of alice"));
        assert!(!functional_subject("a capital of australia"));
        assert!(!functional_subject("the capital"));
        assert!(!functional_subject("the capital of "));
    }
}
