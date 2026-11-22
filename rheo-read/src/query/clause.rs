//! Question clause compilation: tokens to a `Selection`.
//!
//! `mention` is the entity the question names and the slot it fills; `answer`
//! is the slot we report. They are inverses by construction, so the two
//! decisions cannot drift apart.

use crate::graph::{EventRow, GraphReport};
use crate::index::IndexReport;
use crate::reader::{split_words, stopword, tokenize};
use crate::wordnet::WordNet;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Subject,
    Object,
}

impl Slot {
    pub fn role(self) -> &'static str {
        match self {
            Slot::Subject => "agent",
            Slot::Object => "patient",
        }
    }

    fn other(self) -> Self {
        match self {
            Slot::Subject => Slot::Object,
            Slot::Object => Slot::Subject,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub kind: String,
    pub mention: Option<(String, Slot)>,
    pub answer: Slot,
    pub passive: bool,
}

/// Why a question did not compile. Each handler projects this into its own
/// `unknown:` form, so the reason is written once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unparsed {
    Empty,
    Negation,
    NoKind(String),
    NoEntity(String),
    Ambiguous(String),
}

impl Unparsed {
    /// The `unknown:` reason for a count or a first question.
    pub fn unknown(&self) -> String {
        match self {
            Unparsed::NoKind(word) => format!("no attested {word} event"),
            Unparsed::NoEntity(phrase) => {
                format!("no entity named `{phrase}` in this document")
            }
            other => other.to_string(),
        }
    }
}

impl fmt::Display for Unparsed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unparsed::Empty => formatter.write_str("empty question"),
            Unparsed::Negation => formatter.write_str("negation is not supported"),
            Unparsed::NoKind(word) => write!(formatter, "no attested event kind for `{word}`"),
            Unparsed::NoEntity(phrase) => {
                write!(formatter, "no entity named `{phrase}` in this document")
            }
            Unparsed::Ambiguous(text) => write!(formatter, "ambiguous entity at `{text}`"),
        }
    }
}

pub fn compile(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<Selection, Unparsed> {
    let tokens = tokenize(&question.to_lowercase());
    if tokens.is_empty() {
        return Err(Unparsed::Empty);
    }
    if tokens.iter().any(|token| {
        matches!(
            token.as_str(),
            "not" | "never" | "no" | "without" | "cannot"
        ) || token.contains("n't")
    }) {
        return Err(Unparsed::Negation);
    }
    let entity = entity_match(&tokens, &aliases(index))?;
    let by = tokens.iter().position(|token| token == "by");
    let Some((kind_position, kind)) = kind_of_question(&tokens, graph, wordnet) else {
        return Err(Unparsed::NoKind(unknown_word(&tokens, wordnet)));
    };
    let passive = tokens[..kind_position].iter().any(|token| {
        matches!(
            token.as_str(),
            "was" | "were" | "is" | "are" | "been" | "being"
        )
    });
    let answer = answer_slot(
        entity.as_ref().map(|(_, position)| *position),
        by,
        kind_position,
        passive,
    );
    // A `who <verb> <phrase>` question with no admitted entity names an object
    // the ledger cannot filter on. Answering every event of that kind would
    // attribute someone else's action to the asked subject.
    let who_question = tokens
        .first()
        .is_some_and(|token| matches!(token.as_str(), "who" | "whom" | "whose"));
    if who_question && entity.is_none() && answer == Slot::Subject {
        let trailing: Vec<&str> = tokens[kind_position + 1..]
            .iter()
            .map(String::as_str)
            .filter(|token| !trailing_word(token))
            .collect();
        if !trailing.is_empty() {
            return Err(Unparsed::NoEntity(trailing.join(" ")));
        }
    }
    let mention = entity.map(|(id, _)| (id, answer.other()));
    Ok(Selection {
        kind,
        mention,
        answer,
        passive,
    })
}

/// Adverbs and comparison words that may follow the verb without naming an
/// object. Anything else is an object the question asks about.
fn trailing_word(token: &str) -> bool {
    matches!(
        token,
        "first"
            | "last"
            | "most"
            | "least"
            | "then"
            | "later"
            | "before"
            | "after"
            | "now"
            | "today"
            | "once"
            | "again"
            | "happen"
            | "happened"
            | "event"
            | "events"
            | "people"
            | "person"
            | "persons"
            | "time"
            | "times"
            | "case"
            | "cases"
    ) || token.chars().all(|ch| !ch.is_alphanumeric())
}

/// Which slot we report. A mention before the verb fills the subject, so the
/// answer is the object, and back again. `by X` inverts the reading.
fn answer_slot(mention: Option<usize>, by: Option<usize>, kind: usize, passive: bool) -> Slot {
    let Some(position) = mention else {
        return if passive { Slot::Object } else { Slot::Subject };
    };
    if let Some(by) = by {
        if by < position {
            return Slot::Object;
        }
        if by > position && by > kind {
            return Slot::Subject;
        }
    }
    if position < kind {
        Slot::Object
    } else {
        Slot::Subject
    }
}

pub fn select<'a>(graph: &'a GraphReport, selection: &Selection) -> Vec<&'a EventRow> {
    let passive_only = selection.mention.is_none()
        && selection.passive
        && graph
            .admitted()
            .any(|event| event.kind == selection.kind && event.voice == "passive");
    graph
        .admitted()
        .filter(|event| event.kind == selection.kind)
        .filter(|event| !passive_only || event.voice == "passive")
        .filter(|event| match &selection.mention {
            Some((id, slot)) => event.roles.get(slot.role()) == Some(id),
            None => true,
        })
        .filter(|event| event.roles.contains_key(selection.answer.role()))
        .collect()
}

pub fn aliases(index: &IndexReport) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for entity in index.admitted() {
        let mut surfaces: BTreeSet<String> = entity.aliases.clone();
        surfaces.insert(entity.display.clone());
        surfaces.insert(entity.id.clone());
        for surface in surfaces {
            let tokens = tokenize(&surface);
            if !tokens.is_empty() {
                out.push((entity.id.clone(), tokens));
            }
        }
    }
    out.sort_by_key(|left| std::cmp::Reverse(left.1.len()));
    out
}

pub fn entity_match(
    tokens: &[String],
    aliases: &[(String, Vec<String>)],
) -> Result<Option<(String, usize)>, Unparsed> {
    for index in 0..tokens.len() {
        // The longest matching alias wins: `HTML5 Cookbook` is more specific
        // than `HTML5`. Ambiguity remains when two entities tie at that length.
        let mut found: BTreeMap<String, usize> = BTreeMap::new();
        for (id, alias) in aliases {
            if tokens[index..].starts_with(alias) {
                found
                    .entry(id.clone())
                    .and_modify(|length| *length = (*length).max(alias.len()))
                    .or_insert(alias.len());
            }
        }
        if found.is_empty() {
            continue;
        }
        let longest = found.values().copied().max().unwrap_or(0);
        let best: Vec<&String> = found
            .iter()
            .filter(|(_, length)| **length == longest)
            .map(|(id, _)| id)
            .collect();
        if best.len() > 1 {
            return Err(Unparsed::Ambiguous(tokens[index..].join(" ")));
        }
        return Ok(Some((best[0].clone(), index)));
    }
    Ok(None)
}

pub fn display(index: &IndexReport, id: &str) -> String {
    index
        .entities
        .iter()
        .find(|entity| entity.id == id)
        .map(|entity| entity.display.clone())
        .unwrap_or_else(|| id.to_string())
}

/// Every entity named in the question, with the first position it occupies.
pub fn entity_mentions(
    tokens: &[String],
    aliases: &[(String, Vec<String>)],
) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for index in 0..tokens.len() {
        let mut found = BTreeSet::new();
        for (id, alias) in aliases {
            if tokens[index..].starts_with(alias) {
                found.insert(id.clone());
            }
        }
        for id in found {
            if !out.iter().any(|(seen, _)| seen == &id) {
                out.push((id, index));
            }
        }
    }
    out
}

/// A capitalised word in the question that names no entity, verb, or kind.
pub fn unknown_entity(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Option<String> {
    let words = split_words(question);
    let tokens: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    // A word is only known if it sits inside a *matched* alias. `Paul` is not
    // an entity because `Paul Atreides` contains the word: a suggestion is not
    // a merge, and dropping the name would confirm the claim on the other
    // entity alone.
    let mut covered = BTreeSet::new();
    for (_, alias) in aliases(index) {
        for start in 0..tokens.len() {
            if tokens[start..].starts_with(&alias) {
                covered.extend(start..start + alias.len());
            }
        }
    }
    for (position, word) in words.iter().enumerate() {
        if position == 0 || !word.chars().next().is_some_and(char::is_uppercase) {
            continue;
        }
        let lower = word.to_lowercase();
        if is_question_word(&lower)
            || is_pronoun(&lower)
            || covered.contains(&position)
            || stopword(&lower)
            || wordnet.verb_forms().contains(&lower)
            || graph
                .admitted()
                .any(|event| event.kind == wordnet.inflected_lemma(&lower))
        {
            continue;
        }
        return Some(word.clone());
    }
    None
}

/// The word is a token of an admitted alias but not a match on its own:
/// `Bohr` inside `Bohr Atomic Physics`. A suggestion is worth making; a
/// foreign name is not.
pub fn alias_token(index: &IndexReport, word: &str) -> bool {
    let lower = word.to_lowercase();
    aliases(index)
        .iter()
        .any(|(_, alias)| alias.contains(&lower))
}

/// A pronoun is never an entity, capitalised or not.
fn is_pronoun(word: &str) -> bool {
    matches!(
        word,
        "i" | "me"
            | "my"
            | "mine"
            | "we"
            | "us"
            | "our"
            | "ours"
            | "you"
            | "your"
            | "yours"
            | "he"
            | "him"
            | "his"
            | "she"
            | "her"
            | "hers"
            | "it"
            | "its"
            | "they"
            | "them"
            | "their"
            | "theirs"
            | "who"
            | "whom"
            | "whose"
    )
}

pub fn unknown_word(tokens: &[String], wordnet: &WordNet) -> String {
    for (index, token) in tokens.iter().enumerate().rev() {
        if is_question_word(token) {
            continue;
        }
        if super::numeric::cue_offset(tokens, index)
            .is_some_and(|offset| super::numeric::number_at(tokens, index + offset).is_some())
        {
            continue;
        }
        let lemma = wordnet.inflected_lemma(token);
        if wordnet.verb_forms().contains(token) || wordnet.verb_lemmas().contains(&lemma) {
            return lemma;
        }
    }
    tokens
        .iter()
        .find(|token| !is_question_word(token))
        .cloned()
        .unwrap_or_default()
}

pub fn kind_of_question(
    tokens: &[String],
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Option<(usize, String)> {
    let mut found: Option<(usize, i32, String)> = None;
    for (position, token) in tokens.iter().enumerate() {
        if is_question_word(token) {
            continue;
        }
        let lemma = wordnet.inflected_lemma(token);
        if matches!(
            lemma.as_str(),
            "be" | "have"
                | "do"
                | "will"
                | "would"
                | "could"
                | "should"
                | "might"
                | "may"
                | "must"
                | "can"
        ) {
            continue;
        }
        if !graph
            .admitted()
            .any(|event| event.kind == lemma || event.kind == *token)
        {
            continue;
        }
        let mut score = 0i32;
        if position > 0 && crate::closure::is_auxiliary(&tokens[position - 1]) {
            score += 3;
        }
        if token.ends_with("ed") || token.ends_with("ing") {
            score += 2;
        }
        if wordnet.verb_forms().contains(token) {
            score += 1;
        }
        if found.as_ref().is_none_or(|(_, best, _)| score >= *best) {
            found = Some((position, score, lemma));
        }
    }
    found.map(|(position, _, lemma)| (position, lemma))
}

pub fn is_question_word(token: &str) -> bool {
    crate::closure::is_function_word(token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn question_words_are_not_event_kinds() {
        assert!(is_question_word("who"));
        assert!(is_question_word("was"));
        assert!(!is_question_word("possessed"));
    }

    #[test]
    fn duplicate_alias_is_ambiguous() {
        let aliases = vec![
            ("a".to_string(), vec!["baron".to_string()]),
            ("b".to_string(), vec!["baron".to_string()]),
        ];
        let result = entity_match(&["who".to_string(), "baron".to_string()], &aliases);
        assert!(matches!(result, Err(Unparsed::Ambiguous(_))), "{result:?}");
    }

    #[test]
    fn the_mention_and_answer_slots_are_inverse() {
        // "who killed Agarves": the mention is the object; we report the agent.
        assert_eq!(answer_slot(Some(2), None, 1, false), Slot::Subject);
        // "who was killed by Stilgar": mention after `by`; we report the patient.
        assert_eq!(answer_slot(Some(4), Some(3), 2, false), Slot::Object);
        // no mention, passive voice: report the patient.
        assert_eq!(answer_slot(None, None, 2, true), Slot::Object);
    }
}
