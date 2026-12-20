//! One argument-local clause lexicon shared by the readers.
//!
//! The whole argument is prior to its sentences: a clause read by one sentence
//! can disambiguate a boundary in another. Entries are normalized clauses
//! (whitespace-collapsed, case-folded); the lexicon is also a field projection,
//! so its digest and cells travel with the same carrier as the readings.

use crate::field::{Cell, Field};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArgumentLexicon {
    entries: BTreeSet<String>,
}

impl ArgumentLexicon {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase()
            .trim_matches(['.', ',', ';', ':', ' '])
            .to_string()
    }

    pub fn insert(&mut self, text: &str) -> bool {
        let key = Self::normalize(text);
        !key.is_empty() && self.entries.insert(key)
    }

    pub fn from_sentences<S: AsRef<str>>(sentences: impl IntoIterator<Item = S>) -> Self {
        let mut lexicon = Self::new();
        for sentence in sentences {
            lexicon.insert(sentence.as_ref());
        }
        lexicon
    }

    /// Build the glossary of one argument: all premise sentences and the query.
    pub fn from_document(text: &str, query: &str) -> Self {
        let mut lexicon = Self::new();
        for (_, sentence) in crate::propositional::sentences(text) {
            lexicon.insert(&sentence);
        }
        lexicon.insert(query);
        lexicon
    }

    pub fn without(&self, text: &str) -> Self {
        let key = Self::normalize(text);
        Self {
            entries: self
                .entries
                .iter()
                .filter(|entry| **entry != key)
                .cloned()
                .collect(),
        }
    }

    /// True when `text` is a normalized clause contained in any attested
    /// sentence of the argument.
    pub fn contains_clause(&self, text: &str) -> bool {
        let needle = Self::normalize(text);
        !needle.is_empty() && self.entries.iter().any(|entry| entry.contains(&needle))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> impl Iterator<Item = &String> {
        self.entries.iter()
    }

    /// Field projection: every attested clause is one contact cell.
    pub fn field(&self) -> Field {
        let mut field = Field::new();
        for entry in &self.entries {
            field.observe(
                Cell::new(
                    vec!["argument".to_string(), "clause".to_string()],
                    entry.clone(),
                )
                .with_law("argument:lexicon"),
            );
        }
        field
    }

    /// Rebuild the whole-argument lexicon from its field projection.
    pub fn from_field(field: &Field) -> Self {
        let mut lexicon = Self::new();
        for (_, cell) in field.cells() {
            if cell.path.len() == 2 && cell.path[0] == "argument" && cell.path[1] == "clause" {
                lexicon.insert(&cell.label);
            }
        }
        lexicon
    }

    pub fn digest(&self) -> String {
        self.field().digest()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argument_lexicon_normalizes_contains_excludes_and_projects_to_field() {
        let lexicon = ArgumentLexicon::from_document(
            "Either either acids corrode metal or oxygen deficiency causes illness or grasshoppers have shells.\nGrasshoppers have shells.",
            "The claim that grasshoppers have shells is true.",
        );
        assert!(lexicon.contains_clause("acids corrode metal"));
        assert!(lexicon.contains_clause("grasshoppers have shells"));
        let mut scoped = ArgumentLexicon::from_sentences(["The lamp is on.", "The door is open."]);
        scoped.insert("The window is open.");
        let without = scoped.without("The window is open.");
        assert!(without.contains_clause("the lamp is on"));
        assert!(!without.contains_clause("the window is open"));
        let field = lexicon.field();
        assert!(!field.is_empty());
        assert_eq!(Field::replay(field.events()), field);
        assert_eq!(lexicon.digest(), field.digest());
        assert_eq!(ArgumentLexicon::from_field(&field), lexicon);
    }
}
