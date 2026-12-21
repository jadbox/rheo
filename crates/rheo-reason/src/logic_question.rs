//! Prompt-level logic riddles over the one engine and its declared packs.
//!
//! Three bounded binders sit here, each a translation into existing engine
//! objects, never a second reasoner:
//!
//! - a deductive prompt compiles to facts over `corpora/packs/logic.rhl`;
//! - an ordering prompt compiles to `greater/2` facts over `order.rhl`;
//! - a knights-and-knaves prompt enumerates the finite truth assignments and
//!   keeps only the worlds in which every assertion and statement holds.
//!
//! A prompt outside the forms falls through (`None`); an unresolved question
//! is a `Disconnect` naming the missing link.

use crate::domain_pack::DomainPack;
use crate::inquiry::{AssignmentProblem, Disconnect, entails};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogicQuestion {
    Deduction(DeductionQuestion),
    Order(OrderQuestion),
    Knights(KnightsQuestion),
}

impl LogicQuestion {
    /// The declared pack this question needs, if any.
    pub fn pack_name(&self) -> Option<&'static str> {
        match self {
            Self::Deduction(_) => Some("logic.rhl"),
            Self::Order(_) => Some("order.rhl"),
            Self::Knights(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeductionQuestion {
    pub premises: Vec<(String, Vec<String>)>,
    pub query: String,
    pub spans: Vec<String>,
    pub original: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderQuery {
    Extreme {
        dimension: String,
        greatest: bool,
        label: String,
    },
    Compare {
        dimension: String,
        left: String,
        right: String,
        reversed: bool,
        label: String,
    },
    YesNo {
        dimension: String,
        left: String,
        right: String,
        reversed: bool,
        label: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderQuestion {
    /// `(dimension, greater, lesser, span)` facts stated by the prompt.
    pub relations: Vec<(String, String, String, String)>,
    pub query: OrderQuery,
    pub spans: Vec<String>,
    pub original: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnightsQuestion {
    pub entities: Vec<String>,
    pub assertions: Vec<Proposition>,
    pub statements: Vec<(String, Proposition)>,
    pub query: KnightQuery,
    pub spans: Vec<String>,
    pub original: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KnightQuery {
    WhoKnight,
    WhoKnave,
    Role { name: String, knight: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proposition {
    Knight(String),
    Knave(String),
    Same(String, String),
    Different(String, String),
    ExactlyOne(String, String),
    AtLeastOne(String, String),
    Both(String, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicAnswer {
    pub detail: String,
    pub spans: Vec<String>,
}

fn split_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if matches!(ch, '.' | '?' | '!') {
            let sentence = current.trim();
            if !sentence.is_empty() {
                out.push(sentence.to_string());
            }
            current.clear();
        } else {
            current.push(ch);
            if ch == '\n' {
                let sentence = current.trim();
                if !sentence.is_empty() && sentence.ends_with('\n') {
                    out.push(sentence.trim_end().to_string());
                    current.clear();
                }
            }
        }
    }
    let tail = current.trim();
    if !tail.is_empty() {
        out.push(tail.to_string());
    }
    out
}

fn span(index: usize, sentence: &str) -> String {
    format!("prompt:sentence:{}:{sentence}", index + 1)
}

fn strip_article(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    match words.first() {
        Some(word) if matches!(*word, "a" | "an" | "the") && words.len() > 1 => {
            words[1..].join(" ")
        }
        _ => text.to_string(),
    }
}

fn clean_term(text: &str) -> Option<String> {
    let text = text.trim().trim_matches(|ch: char| {
        !ch.is_ascii_alphanumeric() && ch != ' ' && ch != '-' && ch != '_'
    });
    let text = strip_article(&text.to_ascii_lowercase());
    if text.is_empty() || text.len() > 40 {
        return None;
    }
    if text.split_whitespace().count() > 4 {
        return None;
    }
    let valid = text
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == ' ' || ch == '-' || ch == '_');
    valid.then_some(text)
}

fn singular(word: &str) -> String {
    let word = word.trim();
    if word.ends_with("ies") && word.len() > 3 {
        return format!("{}y", &word[..word.len() - 3]);
    }
    if word.ends_with("ses") && word.len() > 3 {
        return word[..word.len() - 2].to_string();
    }
    if word.ends_with('s') && !word.ends_with("ss") && word.len() > 1 {
        return word[..word.len() - 1].to_string();
    }
    word.to_string()
}

fn phrase(text: &str) -> String {
    clean_term(text).unwrap_or_else(|| text.trim().to_ascii_lowercase())
}

fn singular_phrase(text: &str) -> String {
    phrase(text)
        .split_whitespace()
        .map(singular)
        .collect::<Vec<_>>()
        .join(" ")
}

fn proposition_key(text: &str) -> String {
    let text = text
        .trim()
        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != ' ' && ch != '-');
    let lower = text.to_ascii_lowercase();
    let mut words = Vec::new();
    for word in lower.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
        if word.is_empty()
            || matches!(
                word,
                "the"
                    | "a"
                    | "an"
                    | "is"
                    | "are"
                    | "was"
                    | "were"
                    | "be"
                    | "being"
                    | "been"
                    | "that"
            )
        {
            continue;
        }
        words.push(word.to_string());
    }
    words.join("_")
}

fn clause_atom(clause: &str, fallback_holds: bool) -> Option<(String, Vec<String>)> {
    let lower = clause
        .trim()
        .trim_end_matches(['.', '?', '!'])
        .trim()
        .to_ascii_lowercase();
    let lower = lower.strip_prefix("that ").unwrap_or(&lower).trim();
    if lower.is_empty()
        || lower.contains(" not ")
        || lower.starts_with("not ")
        || lower.contains(" no ")
        || lower.starts_with("no ")
        || lower.contains(" never ")
        || lower.starts_with("never ")
        || lower.contains(" if ")
        || lower.starts_with("if ")
        || lower.contains(" unless ")
    {
        return None;
    }
    if let Some(rest) = lower
        .strip_prefix("all ")
        .or_else(|| lower.strip_prefix("every "))
        .or_else(|| lower.strip_prefix("each "))
    {
        for (verb, pred, plural) in [
            (" are ", "is_a", true),
            (" is ", "is_a", false),
            (" have ", "has", true),
            (" has ", "has", false),
        ] {
            if let Some((subject, object)) = rest.split_once(verb) {
                let subject = if plural {
                    singular_phrase(subject)
                } else {
                    phrase(subject)
                };
                let object = if pred == "is_a" {
                    singular_phrase(object)
                } else {
                    phrase(object)
                };
                if subject.is_empty() || object.is_empty() {
                    return None;
                }
                return Some((pred.to_string(), vec![subject, object]));
            }
        }
    }
    // `X is a Y` is a class inclusion; a singular proper name ending in `s`
    // (`Socrates`) is kept, while `are`/`have` plural subjects are singularized.
    for (marker, plural) in [
        (" is a ", false),
        (" is an ", false),
        (" is the ", false),
        (" are a ", true),
        (" are an ", true),
        (" are the ", true),
    ] {
        if let Some((subject, object)) = lower.split_once(marker) {
            let subject = if plural {
                singular_phrase(subject)
            } else {
                phrase(subject)
            };
            let object = if plural {
                singular_phrase(object)
            } else {
                phrase(object)
            };
            if !subject.is_empty() && !object.is_empty() {
                return Some(("is_a".to_string(), vec![subject, object]));
            }
        }
    }
    for (marker, plural_subject) in [(" have ", true), (" has ", false)] {
        if let Some((subject, object)) = lower.split_once(marker) {
            let subject = if plural_subject {
                singular_phrase(subject)
            } else {
                phrase(subject)
            };
            let object = phrase(object);
            if !subject.is_empty() && !object.is_empty() {
                return Some(("has".to_string(), vec![subject, object]));
            }
        }
    }
    if fallback_holds {
        let key = proposition_key(lower);
        if !key.is_empty()
            && key
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic())
        {
            return Some(("holds".to_string(), vec![key]));
        }
    }
    None
}

fn parse_conditional(lower: &str) -> Option<(String, Vec<String>)> {
    let rest = lower.strip_prefix("if ")?;
    let (antecedent, consequent) = if let Some((a, c)) = rest.split_once(',') {
        (a.trim(), c.trim())
    } else if let Some((a, c)) = rest.split_once(" then ") {
        (a.trim(), c.trim())
    } else {
        return None;
    };
    let antecedent = proposition_key(antecedent);
    let consequent = proposition_key(consequent);
    if antecedent.is_empty() || consequent.is_empty() {
        return None;
    }
    Some(("conditional".to_string(), vec![antecedent, consequent]))
}

fn split_deduction_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lower = text.to_ascii_lowercase();
    let cues = [
        ", are ", ", is ", ", does ", ", who ", ", what ", ", which ", ", how ", ", can ", ", do ",
    ];
    let split_at = cues.iter().filter_map(|cue| lower.find(cue)).min();
    if let Some(at) = split_at {
        let head = text[..at].trim();
        let tail = text[at + 1..].trim();
        if !head.is_empty() {
            out.extend(split_sentences(head));
        }
        if !tail.is_empty() {
            out.extend(split_sentences(tail));
        }
    } else {
        out.extend(split_sentences(text));
    }
    out
}

fn parse_deduction(text: &str) -> Option<LogicQuestion> {
    let sentences = split_deduction_sentences(text);
    if sentences.len() < 2 {
        return None;
    }
    let query_index = sentences
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, sentence)| {
            let lower = sentence.to_ascii_lowercase();
            let query_like = text.contains('?') && index == sentences.len() - 1
                || lower.starts_with("does it follow")
                || lower.starts_with("does this follow")
                || lower.starts_with("is it true that")
                || lower.starts_with("is ")
                || lower.starts_with("are all ")
                || lower.starts_with("does ");
            query_like.then_some(index)
        })?;
    let question = &sentences[query_index];
    let lower_question = question.to_ascii_lowercase();
    if [
        "are there ",
        "is there ",
        "are any ",
        "do any ",
        "does any ",
        "what ",
        "who ",
        "where ",
        "when ",
        "why ",
        "how ",
    ]
    .iter()
    .any(|prefix| lower_question.starts_with(prefix))
    {
        return None;
    }
    let clause = if let Some(rest) = lower_question.strip_prefix("does it follow that ") {
        rest.to_string()
    } else if let Some(rest) = lower_question.strip_prefix("does this follow that ") {
        rest.to_string()
    } else if let Some(rest) = lower_question.strip_prefix("does this follow:") {
        rest.to_string()
    } else if let Some(rest) = lower_question.strip_prefix("is it true that ") {
        rest.to_string()
    } else if let Some(rest) = lower_question
        .strip_prefix("does ")
        .and_then(|rest| rest.strip_suffix(" follow"))
    {
        rest.to_string()
    } else if let Some(rest) = lower_question.strip_prefix("is ") {
        // `Is the tank full?` is a proposition query; `Is Socrates a mortal?`
        // is a class query. Prefixing `does it follow that` keeps the article
        // rule identical to the premise rule.
        rest.to_string()
    } else {
        question.to_ascii_lowercase()
    };
    let (pred, args) = if let Some(rest) = lower_question.strip_prefix("are all ") {
        let words: Vec<&str> = rest.trim_end_matches('?').split_whitespace().collect();
        if words.len() != 2 {
            return None;
        }
        (
            "is_a".to_string(),
            vec![singular_phrase(words[0]), singular_phrase(words[1])],
        )
    } else {
        clause_atom(&clause, true)?
    };
    let query = format!(
        "{pred}({})",
        args.iter()
            .map(|arg| arg.replace(' ', "_"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let mut premises = Vec::new();
    let mut spans = Vec::new();
    for (index, sentence) in sentences.iter().enumerate() {
        if index == query_index {
            continue;
        }
        let lower = sentence.to_ascii_lowercase();
        if lower.starts_with("does it follow")
            || lower.starts_with("is it true that")
            || sentence.to_ascii_lowercase().starts_with("why ")
            || sentence.to_ascii_lowercase().starts_with("how ")
        {
            continue;
        }
        let mut parsed_premises = Vec::new();
        if let Some(rest) = lower.strip_prefix("if ")
            && let Some((left, right)) = rest.split_once(" and ")
            && (right.starts_with("all ")
                || right.starts_with("every ")
                || right.starts_with("each "))
        {
            if let Some(atom) = clause_atom(left.trim(), false) {
                parsed_premises.push(atom);
            }
            if let Some(atom) = clause_atom(right.trim(), false) {
                parsed_premises.push(atom);
            }
        }
        if parsed_premises.is_empty()
            && let Some(atom) = parse_conditional(&lower)
                .or_else(|| clause_atom(&lower, false))
                .or_else(|| {
                    // A simple sentence with no article copula is a proposition
                    // fact, e.g. `The tank is full.` -> `holds(tank_full)`.
                    let key = proposition_key(&lower);
                    (!key.is_empty()).then(|| ("holds".to_string(), vec![key]))
                })
        {
            parsed_premises.push(atom);
        }
        if parsed_premises.is_empty() {
            return None;
        }
        premises.extend(parsed_premises);
        spans.push(span(index, sentence));
    }
    if premises.is_empty() {
        return None;
    }
    spans.push(span(query_index, question));
    Some(LogicQuestion::Deduction(DeductionQuestion {
        premises,
        query,
        spans,
        original: text.to_string(),
    }))
}

fn comparative_map(word: &str) -> Option<(&'static str, bool)> {
    Some(match word {
        "taller" => ("tall", false),
        "shorter" => ("tall", true),
        "older" => ("old", false),
        "younger" => ("old", true),
        "heavier" => ("heavy", false),
        "lighter" => ("heavy", true),
        "larger" | "bigger" => ("size", false),
        "smaller" => ("size", true),
        "higher" => ("high", false),
        "lower" => ("high", true),
        "faster" => ("fast", false),
        "slower" => ("fast", true),
        "stronger" => ("strong", false),
        "weaker" => ("strong", true),
        "richer" => ("rich", false),
        "poorer" => ("rich", true),
        "longer" => ("long", false),
        "smarter" => ("smart", false),
        _ => return None,
    })
}

fn superlative_map(word: &str) -> Option<(&'static str, bool)> {
    Some(match word {
        "tallest" => ("tall", true),
        "shortest" => ("tall", false),
        "oldest" => ("old", true),
        "youngest" => ("old", false),
        "heaviest" => ("heavy", true),
        "lightest" => ("heavy", false),
        "largest" | "biggest" => ("size", true),
        "smallest" => ("size", false),
        "highest" => ("high", true),
        "lowest" => ("high", false),
        "fastest" => ("fast", true),
        "slowest" => ("fast", false),
        "strongest" => ("strong", true),
        "weakest" => ("strong", false),
        "richest" => ("rich", true),
        "poorest" => ("rich", false),
        "longest" => ("long", true),
        "smartest" => ("smart", true),
        _ => return None,
    })
}

fn clean_person(text: &str) -> Option<String> {
    let lower = text
        .trim()
        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != ' ');
    if lower.is_empty() || lower.contains(' ') && lower.split_whitespace().count() > 3 {
        return None;
    }
    let valid = lower
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == ' ' || ch == '-');
    if !valid
        || lower
            .split_whitespace()
            .any(|word| word == "the" || word == "a" || word == "an")
    {
        return None;
    }
    Some(lower.to_ascii_lowercase())
}

fn parse_order(text: &str) -> Option<LogicQuestion> {
    let sentences = split_sentences(text);
    if sentences.len() < 2 {
        return None;
    }
    let query_index = sentences
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, sentence)| {
            let lower = sentence.to_ascii_lowercase();
            let query_like = sentence.contains('?')
                || lower.starts_with("who ")
                || lower.starts_with("which ")
                || lower.starts_with("is ")
                || lower.starts_with("are ");
            query_like.then_some(index)
        })?;
    let mut relations = Vec::new();
    let mut spans = Vec::new();
    let mut entities = Vec::new();
    for (index, sentence) in sentences.iter().enumerate() {
        if index == query_index {
            continue;
        }
        let lower = sentence.to_ascii_lowercase();
        let Some((subject, rest)) = lower.split_once(" is ") else {
            continue;
        };
        let Some((adjective, object)) = rest.split_once(" than ") else {
            continue;
        };
        let Some((dimension, reversed)) = comparative_map(adjective.trim()) else {
            continue;
        };
        let Some(subject) = clean_person(subject) else {
            continue;
        };
        let Some(object) = clean_person(object) else {
            continue;
        };
        if subject == object {
            continue;
        }
        let (greater, lesser) = if reversed {
            (object.clone(), subject.clone())
        } else {
            (subject.clone(), object.clone())
        };
        for entity in [&subject, &object] {
            if !entities.contains(entity) {
                entities.push(entity.clone());
            }
        }
        relations.push((
            dimension.to_string(),
            greater,
            lesser,
            span(index, sentence),
        ));
        spans.push(span(index, sentence));
    }
    if relations.is_empty() || entities.len() < 2 {
        return None;
    }
    let question = &sentences[query_index];
    let lower_question = question.to_ascii_lowercase();
    spans.push(span(query_index, question));
    let query = if let Some((key, (dimension, greatest))) = lower_question
        .split(|ch: char| !ch.is_ascii_alphabetic())
        .filter(|word| !word.is_empty())
        .find_map(|word| superlative_map(word).map(|value| (word, value)))
    {
        OrderQuery::Extreme {
            dimension: dimension.to_string(),
            greatest,
            label: key.to_string(),
        }
    } else if let Some((adjective, (dimension, reversed))) = lower_question
        .split(|ch: char| !ch.is_ascii_alphabetic())
        .filter(|word| !word.is_empty())
        .find_map(|word| comparative_map(word).map(|value| (word, value)))
    {
        let mentioned: Vec<String> = entities
            .iter()
            .filter(|entity| {
                lower_question
                    .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != ' ' && ch != '-')
                    .any(|part| part.trim() == entity.as_str())
            })
            .cloned()
            .collect();
        if lower_question.starts_with("is ") || lower_question.starts_with("does ") {
            let rest = lower_question
                .strip_prefix("is ")
                .or_else(|| lower_question.strip_prefix("does "))
                .unwrap_or(&lower_question);
            let (left, right) = rest
                .split_once(" than ")
                .map(|(left, right)| {
                    let left = left.trim_end_matches(adjective).trim().to_string();
                    (left, right.trim_end_matches('?').trim().to_string())
                })
                .unwrap_or_default();
            let left = clean_person(&left)?;
            let right = clean_person(&right)?;
            OrderQuery::YesNo {
                dimension: dimension.to_string(),
                left,
                right,
                reversed,
                label: adjective.to_string(),
            }
        } else if mentioned.len() == 2 {
            OrderQuery::Compare {
                dimension: dimension.to_string(),
                left: mentioned[0].clone(),
                right: mentioned[1].clone(),
                reversed,
                label: adjective.to_string(),
            }
        } else {
            return None;
        }
    } else {
        return None;
    };
    Some(LogicQuestion::Order(OrderQuestion {
        relations,
        query,
        spans,
        original: text.to_string(),
    }))
}

fn clean_name(text: &str) -> Option<String> {
    let trimmed = text
        .trim()
        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != ' ' && ch != '-');
    let lower = trimmed.to_ascii_lowercase();
    if lower.is_empty() || lower.split_whitespace().count() > 3 {
        return None;
    }
    let ok = lower
        .split_whitespace()
        .all(|word| word.len() > 1 && word.chars().all(|ch| ch.is_ascii_alphabetic() || ch == '-'));
    ok.then_some(lower)
}

fn parse_prop(text: &str, speaker: Option<&str>) -> Option<Proposition> {
    let lower = text
        .trim()
        .trim_end_matches(['.', '?', '!'])
        .trim()
        .to_ascii_lowercase();
    let lower = lower.strip_prefix("that ").unwrap_or(&lower).trim();
    if let Some(rest) = lower
        .strip_prefix("exactly one of ")
        .and_then(|rest| rest.strip_suffix(" is a knight"))
        .or_else(|| {
            lower
                .strip_prefix("exactly one of ")
                .and_then(|rest| rest.strip_suffix(" are knights"))
        })
    {
        let (a, b) = rest.split_once(" and ")?;
        return Some(Proposition::ExactlyOne(clean_name(a)?, clean_name(b)?));
    }
    if let Some(rest) = lower
        .strip_prefix("at least one of ")
        .and_then(|rest| rest.strip_suffix(" is a knight"))
        .or_else(|| {
            lower
                .strip_prefix("at least one of ")
                .and_then(|rest| rest.strip_suffix(" are knights"))
        })
    {
        let (a, b) = rest.split_once(" and ")?;
        return Some(Proposition::AtLeastOne(clean_name(a)?, clean_name(b)?));
    }
    if let Some(rest) = lower
        .strip_prefix("both ")
        .and_then(|rest| rest.strip_suffix(" are knights"))
    {
        let (a, b) = rest.split_once(" and ")?;
        return Some(Proposition::Both(clean_name(a)?, clean_name(b)?));
    }
    if let Some((names, tail)) = lower.split_once(" are ") {
        let (a, b) = names.split_once(" and ")?;
        if tail.contains("same kind") || tail.contains("same type") {
            return Some(Proposition::Same(clean_name(a)?, clean_name(b)?));
        }
        if tail.contains("different kind")
            || tail.contains("different type")
            || tail.contains("opposite")
        {
            return Some(Proposition::Different(clean_name(a)?, clean_name(b)?));
        }
    }
    if let Some(name) = lower
        .strip_suffix(" is a knight")
        .or_else(|| lower.strip_suffix(" is a knight"))
    {
        let name = if matches!(name, "i" | "me") {
            speaker?.to_string()
        } else {
            clean_name(name)?
        };
        return Some(Proposition::Knight(name));
    }
    if let Some(name) = lower
        .strip_suffix(" is a knave")
        .or_else(|| lower.strip_suffix(" is a liar"))
    {
        let name = if matches!(name, "i" | "me") {
            speaker?.to_string()
        } else {
            clean_name(name)?
        };
        return Some(Proposition::Knave(name));
    }
    None
}

fn prop_entities(prop: &Proposition, out: &mut BTreeSet<String>) {
    match prop {
        Proposition::Knight(name) | Proposition::Knave(name) => {
            out.insert(name.clone());
        }
        Proposition::Same(a, b)
        | Proposition::Different(a, b)
        | Proposition::ExactlyOne(a, b)
        | Proposition::AtLeastOne(a, b)
        | Proposition::Both(a, b) => {
            out.insert(a.clone());
            out.insert(b.clone());
        }
    }
}

fn parse_knights(text: &str) -> Option<LogicQuestion> {
    let sentences = split_sentences(text);
    if sentences.len() < 2 || !text.contains('?') {
        return None;
    }
    let query_index = sentences.len() - 1;
    let question = &sentences[query_index];
    let lower_question = question.to_ascii_lowercase();
    let mut entities = BTreeSet::new();
    let mut assertions = Vec::new();
    let mut statements = Vec::new();
    let mut spans = Vec::new();
    for (index, sentence) in sentences.iter().enumerate() {
        if index == query_index {
            continue;
        }
        let lower = sentence
            .trim()
            .trim_end_matches(['.', '?', '!'])
            .trim()
            .to_ascii_lowercase();
        if let Some((speaker, proposition)) = lower.split_once(" says ") {
            let speaker = clean_name(speaker)?;
            let proposition = parse_prop(proposition, Some(&speaker))?;
            prop_entities(&proposition, &mut entities);
            entities.insert(speaker.clone());
            statements.push((speaker, proposition));
            spans.push(span(index, sentence));
            continue;
        }
        if let Some(proposition) = parse_prop(&lower, None) {
            prop_entities(&proposition, &mut entities);
            assertions.push(proposition);
            spans.push(span(index, sentence));
            continue;
        }
        return None;
    }
    if statements.is_empty() || entities.is_empty() || entities.len() > 8 {
        return None;
    }
    let query = if lower_question.contains("who") && lower_question.contains("knight") {
        KnightQuery::WhoKnight
    } else if lower_question.contains("who")
        && (lower_question.contains("knave") || lower_question.contains("liar"))
    {
        KnightQuery::WhoKnave
    } else {
        let rest = lower_question.strip_prefix("is ")?;
        let (name, role) = rest
            .split_once(" a knight")
            .map(|(name, _)| (name, true))
            .or_else(|| rest.split_once(" a knave").map(|(name, _)| (name, false)))
            .or_else(|| rest.split_once(" a liar").map(|(name, _)| (name, false)))?;
        KnightQuery::Role {
            name: clean_name(name)?,
            knight: role,
        }
    };
    spans.push(span(query_index, question));
    Some(LogicQuestion::Knights(KnightsQuestion {
        entities: entities.into_iter().collect(),
        assertions,
        statements,
        query,
        spans,
        original: text.to_string(),
    }))
}

/// Read a prompt-only logic riddle into its engine projection.
pub fn parse_logic_question(text: &str) -> Option<LogicQuestion> {
    // A practical choice ("Should I walk or drive?") is a choice inquiry, not
    // a deductive riddle: do not capture it as a `holds(...)` proposition.
    if crate::inquiry::parse_choice_question(text).is_some() {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    if (lower.contains(" says ") || lower.contains(" knight") || lower.contains(" knave"))
        && let Some(question) = parse_knights(text)
    {
        return Some(question);
    }
    if let Some(question) = parse_order(text) {
        return Some(question);
    }
    parse_deduction(text)
}

fn problem(premises: &[(String, Vec<String>)]) -> AssignmentProblem {
    AssignmentProblem {
        entities: Vec::new(),
        slots: Vec::new(),
        premises: premises.to_vec(),
        constraints: Vec::new(),
    }
}

/// Decide a deductive prompt through the logic pack and the engine's
/// entailment projection.
pub fn answer_deduction(
    question: &DeductionQuestion,
    pack: &DomainPack,
) -> Result<LogicAnswer, Disconnect> {
    let problem = problem(&question.premises);
    let proven = entails(&problem, pack, &question.query)?;
    if !proven {
        return Err(Disconnect::MissingPremise {
            atom: question.query.clone(),
        });
    }
    Ok(LogicAnswer {
        detail: format!(
            "yes: the premises entail `{}` under pack {}.",
            question.query, pack.name
        ),
        spans: question.spans.clone(),
    })
}

fn order_problem(question: &OrderQuestion, dimension: &str) -> AssignmentProblem {
    let premises = question
        .relations
        .iter()
        .filter(|(dim, _, _, _)| dim == dimension)
        .map(|(_, greater, lesser, _)| {
            ("greater".to_string(), vec![greater.clone(), lesser.clone()])
        })
        .collect::<Vec<_>>();
    problem(&premises)
}

fn order_entities(question: &OrderQuestion, dimension: &str) -> Vec<String> {
    let mut entities = Vec::new();
    for (dim, greater, lesser, _) in &question.relations {
        if dim != dimension {
            continue;
        }
        for entity in [greater, lesser] {
            if !entities.contains(entity) {
                entities.push(entity.clone());
            }
        }
    }
    entities
}

/// Decide an ordering prompt over the declared `order.rhl` transitivity pack.
pub fn answer_order(
    question: &OrderQuestion,
    pack: &DomainPack,
) -> Result<LogicAnswer, Disconnect> {
    let dimension = match &question.query {
        OrderQuery::Extreme { dimension, .. }
        | OrderQuery::Compare { dimension, .. }
        | OrderQuery::YesNo { dimension, .. } => dimension.as_str(),
    };
    let problem = order_problem(question, dimension);
    if problem.premises.is_empty() {
        return Err(Disconnect::MissingPremise {
            atom: "a stated comparison in this dimension".to_string(),
        });
    }
    let entities = order_entities(question, dimension);
    for entity in &entities {
        if entails(&problem, pack, &format!("greater({entity}, {entity})"))? {
            let premise_spans: Vec<&str> = question
                .relations
                .iter()
                .filter(|(dim, _, _, _)| dim == dimension)
                .map(|(_, _, _, span)| span.as_str())
                .collect();
            return Err(Disconnect::Contradiction {
                left: premise_spans
                    .first()
                    .map(|span| (*span).to_string())
                    .unwrap_or_default(),
                right: premise_spans
                    .last()
                    .map(|span| (*span).to_string())
                    .unwrap_or_default(),
            });
        }
    }
    let greater = |left: &str, right: &str| -> Result<bool, Disconnect> {
        entails(&problem, pack, &format!("greater({left}, {right})"))
    };
    match &question.query {
        OrderQuery::Extreme {
            greatest, label, ..
        } => {
            if entities.len() < 2 {
                return Err(Disconnect::MissingPremise {
                    atom: "at least two compared entities".to_string(),
                });
            }
            let mut winners = Vec::new();
            for candidate in &entities {
                let mut wins = true;
                for other in &entities {
                    if other == candidate {
                        continue;
                    }
                    let pair = if *greatest {
                        greater(candidate, other)?
                    } else {
                        greater(other, candidate)?
                    };
                    if !pair {
                        wins = false;
                        break;
                    }
                }
                if wins {
                    winners.push(candidate.clone());
                }
            }
            match winners.len() {
                1 => Ok(LogicAnswer {
                    detail: format!(
                        "{} is the {label}: {}.",
                        capitalise(&winners[0]),
                        question
                            .relations
                            .iter()
                            .filter(|(dim, _, _, _)| dim == dimension)
                            .map(|(_, greater, lesser, _)| format!("{greater} > {lesser}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    spans: question.spans.clone(),
                }),
                0 => Err(Disconnect::MissingPremise {
                    atom: format!("a unique {label} in the stated comparisons"),
                }),
                _ => Err(Disconnect::Divergence {
                    detail: format!(
                        "the stated comparisons leave several candidates for {label}: {}",
                        winners.join(", ")
                    ),
                }),
            }
        }
        OrderQuery::Compare {
            left,
            right,
            reversed,
            label,
            ..
        } => {
            let (want_left, want_right) = if *reversed {
                (right, left)
            } else {
                (left, right)
            };
            let left_greater = greater(want_left, want_right)?;
            let right_greater = greater(want_right, want_left)?;
            let winner = if left_greater {
                Some(left)
            } else if right_greater {
                Some(right)
            } else {
                None
            };
            match winner {
                Some(winner) => Ok(LogicAnswer {
                    detail: format!("{winner} is the {label}."),
                    spans: question.spans.clone(),
                }),
                None => Err(Disconnect::MissingPremise {
                    atom: format!("a stated comparison between {left} and {right}"),
                }),
            }
        }
        OrderQuery::YesNo {
            left,
            right,
            reversed,
            label,
            ..
        } => {
            let (want_left, want_right) = if *reversed {
                (right, left)
            } else {
                (left, right)
            };
            if greater(want_left, want_right)? {
                Ok(LogicAnswer {
                    detail: format!("yes: {left} is {label} than {right}."),
                    spans: question.spans.clone(),
                })
            } else if greater(want_right, want_left)? {
                Ok(LogicAnswer {
                    detail: format!("no: {right} is {label} than {left}."),
                    spans: question.spans.clone(),
                })
            } else {
                Err(Disconnect::MissingPremise {
                    atom: format!("a stated comparison between {left} and {right}"),
                })
            }
        }
    }
}

fn capitalise(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn prop_holds(prop: &Proposition, knight: &BTreeMap<String, bool>) -> bool {
    let is_knight = |name: &str| *knight.get(name).unwrap_or(&false);
    match prop {
        Proposition::Knight(name) => is_knight(name),
        Proposition::Knave(name) => !is_knight(name),
        Proposition::Same(a, b) => is_knight(a) == is_knight(b),
        Proposition::Different(a, b) => is_knight(a) != is_knight(b),
        Proposition::ExactlyOne(a, b) => is_knight(a) != is_knight(b),
        Proposition::AtLeastOne(a, b) => is_knight(a) || is_knight(b),
        Proposition::Both(a, b) => is_knight(a) && is_knight(b),
    }
}

/// Enumerate the finite truth assignments of a knights-and-knaves prompt and
/// project the unique/forced answer. Every surviving world is checked against
/// every assertion and every speaker's own type.
pub fn answer_knights(question: &KnightsQuestion) -> Result<LogicAnswer, Disconnect> {
    let n = question.entities.len();
    if n == 0 || n > 8 {
        return Err(Disconnect::OutOfBound {
            detail: format!("{n} entities exceed the truth-assignment bound of 8"),
        });
    }
    let mut survivors: Vec<BTreeMap<String, bool>> = Vec::new();
    for mask in 0..(1u16 << n) {
        let mut world = BTreeMap::new();
        for (index, entity) in question.entities.iter().enumerate() {
            world.insert(entity.clone(), (mask & (1 << index)) != 0);
        }
        let assertions_hold = question
            .assertions
            .iter()
            .all(|prop| prop_holds(prop, &world));
        let statements_hold = question.statements.iter().all(|(speaker, prop)| {
            let speaker_knight = *world.get(speaker).unwrap_or(&false);
            speaker_knight == prop_holds(prop, &world)
        });
        if assertions_hold && statements_hold {
            survivors.push(world);
        }
    }
    if survivors.is_empty() {
        return Err(Disconnect::Contradiction {
            left: question.spans.first().cloned().unwrap_or_default(),
            right: question.spans.last().cloned().unwrap_or_default(),
        });
    }
    let assignment = |world: &BTreeMap<String, bool>| -> String {
        question
            .entities
            .iter()
            .map(|entity| {
                let role = if world.get(entity).copied().unwrap_or(false) {
                    "knight"
                } else {
                    "knave"
                };
                format!("{entity} is a {role}")
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    match &question.query {
        KnightQuery::WhoKnight | KnightQuery::WhoKnave => {
            let want_knight = matches!(question.query, KnightQuery::WhoKnight);
            let answer_sets: BTreeSet<BTreeSet<String>> = survivors
                .iter()
                .map(|world| {
                    world
                        .iter()
                        .filter(|(_, knight)| **knight == want_knight)
                        .map(|(name, _)| name.clone())
                        .collect()
                })
                .collect();
            if answer_sets.len() != 1 {
                return Err(Disconnect::Divergence {
                    detail: format!(
                        "the statements leave several possible role assignments: {}",
                        survivors
                            .iter()
                            .map(assignment)
                            .collect::<Vec<_>>()
                            .join("; ")
                    ),
                });
            }
            let names: Vec<String> = answer_sets
                .into_iter()
                .next()
                .unwrap_or_default()
                .into_iter()
                .collect();
            let role = if want_knight { "knight" } else { "knave" };
            let detail = if names.is_empty() {
                format!("no one is a {role}: {}.", assignment(&survivors[0]))
            } else {
                format!(
                    "{} is a {role}.",
                    names
                        .iter()
                        .map(|n| capitalise(n))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            Ok(LogicAnswer {
                detail,
                spans: question.spans.clone(),
            })
        }
        KnightQuery::Role { name, knight } => {
            let mut values = BTreeSet::new();
            for world in &survivors {
                values.insert(*world.get(name).unwrap_or(&false));
            }
            if values.len() != 1 {
                return Err(Disconnect::Divergence {
                    detail: format!(
                        "the statements do not determine whether {name} is a knight: {}",
                        survivors
                            .iter()
                            .map(assignment)
                            .collect::<Vec<_>>()
                            .join("; ")
                    ),
                });
            }
            let actual = *values.iter().next().unwrap_or(&false);
            let yes = actual == *knight;
            let role = if *knight { "knight" } else { "knave" };
            Ok(LogicAnswer {
                detail: format!(
                    "{}: {name} is {} {role}.",
                    if yes { "yes" } else { "no" },
                    if yes { "a" } else { "not" }
                ),
                spans: question.spans.clone(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain_pack::DomainPack;

    fn logic_pack() -> DomainPack {
        DomainPack::parse(include_str!("../../../corpora/packs/logic.rhl")).expect("logic pack")
    }

    fn order_pack() -> DomainPack {
        DomainPack::parse(include_str!("../../../corpora/packs/order.rhl")).expect("order pack")
    }

    fn answer(question: &str) -> Result<LogicAnswer, Disconnect> {
        let parsed = parse_logic_question(question).expect("parsed question");
        match parsed {
            LogicQuestion::Deduction(q) => answer_deduction(&q, &logic_pack()),
            LogicQuestion::Order(q) => answer_order(&q, &order_pack()),
            LogicQuestion::Knights(q) => answer_knights(&q),
        }
    }

    #[test]
    fn deductive_chain_proves_and_a_missing_link_is_unknown() {
        let proof = answer(
            "Socrates is a man. Every man is a mortal. Does it follow that Socrates is a mortal?",
        )
        .expect("proven");
        assert!(proof.detail.starts_with("yes:"), "{}", proof.detail);
        assert_eq!(proof.spans.len(), 3);

        let missing = answer("Socrates is a man. Does it follow that Socrates is a mortal?")
            .expect_err("missing link");
        assert_eq!(missing.kind(), "missing_premise");
    }

    #[test]
    fn modus_ponens_holds_and_affirming_the_consequent_does_not() {
        let proof = answer(
            "If the tank is full, the pump is off. The tank is full. Does it follow that the pump is off?",
        )
        .expect("modus ponens");
        assert!(proof.detail.starts_with("yes:"), "{}", proof.detail);
        let fallacy = answer(
            "If the tank is full, the pump is off. The pump is off. Does it follow that the tank is full?",
        )
        .expect_err("affirming the consequent");
        assert_eq!(fallacy.kind(), "missing_premise");
    }

    #[test]
    fn inheritance_and_universal_chain_use_the_pack() {
        let inheritance = answer(
            "An eagle is a bird. Birds have feathers. Does it follow that an eagle has feathers?",
        )
        .expect("inheritance");
        assert!(
            inheritance.detail.starts_with("yes:"),
            "{}",
            inheritance.detail
        );
        let universal = answer(
            "If all bloops are razzies and all razzies are lazzies, are all bloops lazzies?",
        )
        .expect("universal chain");
        assert!(universal.detail.starts_with("yes:"), "{}", universal.detail);
    }

    #[test]
    fn ordering_extremes_compare_and_twins_flip() {
        let tallest = answer("Alice is taller than Bob. Bob is taller than Carol. Who is tallest?")
            .expect("tallest");
        assert!(
            tallest.detail.starts_with("Alice is the tallest"),
            "{}",
            tallest.detail
        );
        let yes = answer(
            "Alice is taller than Bob. Bob is taller than Carol. Is Alice taller than Carol?",
        )
        .expect("yes");
        assert!(yes.detail.starts_with("yes:"), "{}", yes.detail);
        let unknown =
            answer("Alice is taller than Bob. Carol is taller than Dave. Who is tallest?")
                .expect_err("incomparable");
        assert_eq!(unknown.kind(), "missing_premise");
        let divergent = answer(
            "Alice is taller than Bob. Carol is taller than Dave. Is Alice taller than Carol?",
        )
        .expect_err("unrelated");
        assert_eq!(divergent.kind(), "missing_premise");
    }

    #[test]
    fn knight_assignment_finds_the_intended_answer_and_unknowns() {
        let solved = answer(
            "Exactly one of Alice and Bob is a knight. Alice says Bob is a knave. Bob says Alice and Bob are the same kind. Who is a knight?",
        )
        .expect("unique knight");
        assert!(
            solved.detail.contains("Alice is a knight"),
            "{}",
            solved.detail
        );
        let role = answer(
            "Exactly one of Alice and Bob is a knight. Alice says Bob is a knave. Bob says Alice and Bob are the same kind. Is Alice a knight?",
        )
        .expect("role");
        assert!(role.detail.starts_with("yes:"), "{}", role.detail);
        let divergence =
            answer("Alice says Bob is a knight. Who is a knight?").expect_err("two worlds");
        assert_eq!(divergence.kind(), "divergence");
        let contradiction = answer("Alice says Alice is a knave. Who is a knight?")
            .expect_err("liar paradox has no world");
        assert_eq!(contradiction.kind(), "contradiction");
    }

    #[test]
    fn pack_named_and_non_logic_question_falls_through() {
        let parsed = parse_logic_question(
            "Socrates is a man. Every man is a mortal. Does it follow that Socrates is a mortal?",
        )
        .expect("deduction");
        assert_eq!(parsed.pack_name(), Some("logic.rhl"));
        assert!(parse_logic_question("Who wrote Hamlet?").is_none());
    }
}
