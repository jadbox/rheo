//! Whole-context candidate reading over one field.
//!
//! A reader does not commit its first local parse. It proposes candidate cuts;
//! the field supplies the whole argument's attested clauses. A unique reading
//! key with the strongest attested coverage wins, while unresolved or tied
//! candidates stay a named frontier or refusal. Candidate order never changes
//! the result.

use crate::argument::ArgumentLexicon;
use crate::field::{CellSpan, Field};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CandidateCut {
    pub id: String,
    /// Canonical reading identity. Candidates with the same key propose the
    /// same meaning with different boundaries/provenance.
    pub key: String,
    pub required: Vec<String>,
    pub span: Option<CellSpan>,
}

impl CandidateCut {
    pub fn new(id: impl Into<String>, key: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            key: key.into(),
            required: Vec::new(),
            span: None,
        }
    }

    pub fn requiring(mut self, clauses: &[&str]) -> Self {
        self.required = clauses.iter().map(|clause| (*clause).to_string()).collect();
        self
    }

    pub fn at(mut self, source: impl Into<String>, line: usize) -> Self {
        self.span = Some(CellSpan::new(source, line));
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadingResolution {
    Chosen(CandidateCut),
    Frontier(Vec<String>),
    Refused(String),
}

/// Resolve candidate cuts against the whole attested clause field.
///
/// Score is `(attested_sides, attested_clause_chars)`. A unique maximum key
/// wins; a tie between different keys is a named frontier, and no attested
/// side with multiple candidates is also a frontier rather than a guess.
/// Candidate order is normalized before resolution.
pub fn resolve_candidates(candidates: &[CandidateCut], field: &Field) -> ReadingResolution {
    let lexicon = ArgumentLexicon::from_field(field);
    resolve_candidates_with_lexicon(candidates, &lexicon)
}

/// Resolve candidates against an already-built argument lexicon. Used by live
/// readers whose whole-argument context is a field-backed `ArgumentLexicon`.
pub fn resolve_candidates_with_lexicon(
    candidates: &[CandidateCut],
    lexicon: &ArgumentLexicon,
) -> ReadingResolution {
    if candidates.is_empty() {
        return ReadingResolution::Refused("no candidate cuts".to_string());
    }
    let mut unique: Vec<CandidateCut> = Vec::new();
    for candidate in candidates {
        if !unique.contains(candidate) {
            unique.push(candidate.clone());
        }
    }
    unique.sort();
    if unique.len() == 1 {
        return ReadingResolution::Chosen(unique.remove(0));
    }
    let score = |candidate: &CandidateCut| -> (usize, usize) {
        let mut sides = 0usize;
        let mut chars = 0usize;
        for clause in &candidate.required {
            if lexicon.contains_clause(clause) {
                sides += 1;
                chars += ArgumentLexicon::normalize(clause).len();
            }
        }
        (sides, chars)
    };
    let best = unique.iter().map(score).max().unwrap_or((0, 0));
    if best.0 == 0 {
        return ReadingResolution::Frontier(unique.iter().map(|c| c.id.clone()).collect());
    }
    let top: Vec<CandidateCut> = unique
        .iter()
        .filter(|c| score(c) == best)
        .cloned()
        .collect();
    let keys: BTreeSet<&str> = top.iter().map(|c| c.key.as_str()).collect();
    if keys.len() == 1 {
        return ReadingResolution::Chosen(top.into_iter().next().expect("non-empty top"));
    }
    ReadingResolution::Frontier(top.iter().map(|c| c.id.clone()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(entries: &[&str]) -> Field {
        let lexicon = ArgumentLexicon::from_sentences(entries);
        lexicon.field()
    }

    #[test]
    fn attested_whole_context_chooses_one_candidate_and_is_order_invariant() {
        let context = field(&["the lamp is on"]);
        let first = CandidateCut::new("cut-1", "lamp").requiring(&["the lamp is on"]);
        let second = CandidateCut::new("cut-2", "door").requiring(&["the door is open"]);
        let forward = resolve_candidates(&[first.clone(), second.clone()], &context);
        let reverse = resolve_candidates(&[second.clone(), first.clone()], &context);
        assert_eq!(forward, reverse);
        assert_eq!(forward, ReadingResolution::Chosen(first.clone()));
        let irrelevant = field(&["the lamp is on", "some unrelated fact"]);
        assert_eq!(
            resolve_candidates(&[first.clone(), second.clone()], &irrelevant),
            forward
        );
    }

    #[test]
    fn unresolved_or_tied_candidates_are_a_named_frontier_not_a_guess() {
        let none = field(&["some unrelated fact"]);
        let first = CandidateCut::new("cut-1", "lamp").requiring(&["lamp is on"]);
        let second = CandidateCut::new("cut-2", "bell").requiring(&["bell is on"]);
        assert_eq!(
            resolve_candidates(&[first.clone(), second.clone()], &none),
            ReadingResolution::Frontier(vec!["cut-1".to_string(), "cut-2".to_string()])
        );
        let both = field(&["lamp is on", "bell is on"]);
        assert!(matches!(
            resolve_candidates(&[first, second], &both),
            ReadingResolution::Frontier(_)
        ));
    }

    #[test]
    fn same_key_candidates_are_one_reading_and_empty_is_refused() {
        let context = field(&["the lamp is on"]);
        let one = CandidateCut::new("cut-1", "lamp").requiring(&["the lamp is on"]);
        let two = CandidateCut::new("cut-2", "lamp").requiring(&["the lamp is on"]);
        assert_eq!(
            resolve_candidates(&[one, two], &context),
            ReadingResolution::Chosen(
                CandidateCut::new("cut-1", "lamp").requiring(&["the lamp is on"])
            )
        );
        assert_eq!(
            resolve_candidates(&[], &context),
            ReadingResolution::Refused("no candidate cuts".to_string())
        );
    }
}
