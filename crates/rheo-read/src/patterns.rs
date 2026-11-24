//! Conservative sentence patterns over tokens: definitions, active/passive
//! relations, and explicit negation. Each parse carries a page and sentence
//! span. Multiple parses are kept; the gate decides.

use crate::closure::{is_auxiliary, is_determiner};
use crate::reader::{pages, sentences, stopword, tokenize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PatternParse {
    pub page: usize,
    pub sentence: String,
    pub pattern: String,
    pub subject: String,
    pub verb: String,
    pub object: String,
    pub negative: bool,
    pub roles: BTreeMap<String, String>,
}

pub fn parse_text(text: &str, verbs: &BTreeSet<String>) -> Vec<PatternParse> {
    let mut out = Vec::new();
    for page in pages(text) {
        for sentence in sentences(&page.text) {
            out.extend(parse_sentence(&sentence, page.number, verbs));
        }
    }
    out
}

pub fn parse_sentence(sentence: &str, page: usize, verbs: &BTreeSet<String>) -> Vec<PatternParse> {
    let tokens = tokenize(sentence);
    if tokens.is_empty() {
        return Vec::new();
    }
    let lower: Vec<String> = tokens.iter().map(|token| token.to_lowercase()).collect();
    if has_negation(&lower) {
        return negation_parse(sentence, page, &lower, verbs)
            .into_iter()
            .collect();
    }
    let mut out = definitions(sentence, page, &lower, verbs);
    out.extend(relations(sentence, page, &lower, verbs));
    out
}

fn has_negation(tokens: &[String]) -> bool {
    tokens.iter().enumerate().any(|(index, token)| {
        if token == "no"
            && tokens
                .get(index + 1)
                .is_some_and(|next| next == "matter" || next == "doubt")
        {
            return false;
        }
        matches!(
            token.as_str(),
            "not" | "never" | "no" | "without" | "cannot" | "none"
        ) || token.contains("n't")
    })
}

fn negation_parse(
    sentence: &str,
    page: usize,
    tokens: &[String],
    verbs: &BTreeSet<String>,
) -> Option<PatternParse> {
    let negation = tokens.iter().position(|token| {
        matches!(
            token.as_str(),
            "not" | "never" | "no" | "without" | "cannot" | "none"
        ) || token.contains("n't")
    })?;
    let (verb_index, verb) = tokens
        .iter()
        .enumerate()
        .skip(negation + 1)
        .find(|(_, token)| verbs.contains(*token))?;
    let subject = phrase(&tokens[..negation], true);
    let object = phrase(&tokens[verb_index + 1..], false).replace_first("by ");
    if subject.is_empty() || object.is_empty() {
        return None;
    }
    Some(PatternParse {
        page,
        sentence: sentence.to_string(),
        pattern: "negation".to_string(),
        subject,
        verb: verb.clone(),
        object,
        negative: true,
        roles: BTreeMap::new(),
    })
}

fn definitions(
    sentence: &str,
    page: usize,
    tokens: &[String],
    verbs: &BTreeSet<String>,
) -> Vec<PatternParse> {
    let mut out = Vec::new();
    if let Some(index) = window(tokens, &["is", "defined", "as"])
        .or_else(|| window(tokens, &["are", "defined", "as"]))
        .or_else(|| window(tokens, &["was", "defined", "as"]))
        .or_else(|| window(tokens, &["were", "defined", "as"]))
    {
        push_definition(
            &mut out,
            sentence,
            page,
            "definition",
            phrase(&tokens[..index], true),
            "is defined as".to_string(),
            phrase(&tokens[index + 3..], false),
        );
        return out;
    }
    // Copula definition: `Ownership is a set of rules`. The definiendum is a
    // short noun phrase before the first copula; a clause that merely contains
    // `is` is filtered by that bound and by the term filter in `what_is`.
    if let Some(index) = tokens
        .iter()
        .position(|token| token == "is" || token == "are")
    {
        let subject = phrase(&tokens[..index], true);
        let object = phrase(&tokens[index + 1..], false);
        let words: Vec<&str> = subject.split_whitespace().collect();
        // A conjunction, pronoun, or repeated heading is a clause, not a
        // definiendum; a passive `is moved` has no definiens.
        let clause = words.first().is_some_and(|word| {
            matches!(
                *word,
                "because"
                    | "although"
                    | "though"
                    | "if"
                    | "when"
                    | "while"
                    | "since"
                    | "as"
                    | "that"
                    | "which"
                    | "this"
                    | "it"
                    | "there"
                    | "unlike"
                    | "like"
                    | "despite"
                    | "they"
                    | "he"
                    | "she"
                    | "we"
                    | "you"
                    | "i"
            )
        });
        let repeated = words.len() >= 2 && words[words.len() - 1] == words[words.len() - 2];
        // A multi-word subject that contains a verb is a clause: `text asserts
        // that process` is not a definiendum. A single word may be a noun whose
        // form coincides with a verb (`closures`).
        let verb_in_subject = words.len() > 1 && words.iter().any(|word| verbs.contains(*word));
        let passive = tokens
            .get(index + 1)
            .is_some_and(|token| verbs.contains(token));
        // A singular definition is a noun phrase: `is a set of rules`. A plural
        // one may omit the article (`are anonymous functions`) but not be an
        // adverb + adjective or an adjective + preposition.
        let object_head = tokens.get(index + 1);
        let object_second = tokens.get(index + 2);
        let adverb = object_head.is_some_and(|token| token.ends_with("ly"));
        let preposition = object_second.is_some_and(|token| {
            matches!(
                token.as_str(),
                "to" | "of" | "for" | "in" | "with" | "by" | "on" | "at" | "from" | "as" | "than"
            )
        });
        let noun_phrase = tokens[index] == "are"
            && object.split_whitespace().count() >= 2
            && !adverb
            && !preposition;
        let article = object_head.is_some_and(|token| matches!(token.as_str(), "a" | "an" | "the"));
        if words.len() <= 4
            && !clause
            && !repeated
            && !verb_in_subject
            && !passive
            && (article || noun_phrase)
        {
            push_definition(
                &mut out,
                sentence,
                page,
                "definition",
                subject,
                tokens[index].clone(),
                object,
            );
        }
    }
    if let Some(index) = tokens
        .iter()
        .position(|token| token == "means" || token == "mean")
    {
        let subject = phrase(&tokens[..index], true);
        // `the mean self-acceleration` is an adjective, not a definition cue.
        // A definiendum is short; a clause that happens to contain `mean` is not.
        if subject.split_whitespace().count() <= 5 {
            push_definition(
                &mut out,
                sentence,
                page,
                "definition",
                subject,
                tokens[index].clone(),
                phrase(&tokens[index + 1..], false),
            );
        }
    }
    if let Some(index) = tokens
        .iter()
        .position(|token| token == "requires" || token == "require")
    {
        push_definition(
            &mut out,
            sentence,
            page,
            "requires",
            phrase(&tokens[..index], true),
            tokens[index].clone(),
            phrase(&tokens[index + 1..], false),
        );
    }
    if let Some(index) = tokens
        .iter()
        .position(|token| token == "depends" || token == "depend")
    {
        let object_start = tokens[index + 1..]
            .iter()
            .position(|token| token == "on")
            .map(|offset| index + 2 + offset)
            .unwrap_or(index + 1);
        push_definition(
            &mut out,
            sentence,
            page,
            "depends_on",
            phrase(&tokens[..index], true),
            "depends on".to_string(),
            phrase(&tokens[object_start..], false),
        );
    }
    if let Some(index) = tokens
        .iter()
        .position(|token| token == "has" || token == "have" || token == "had")
        && tokens.get(index + 1).is_some_and(|token| token != "been")
    {
        let subject = phrase(&tokens[..index], true);
        let object = phrase(&tokens[index + 1..], false);
        if subject.split_whitespace().count() <= 5 && object.split_whitespace().count() <= 5 {
            push_definition(
                &mut out,
                sentence,
                page,
                "has",
                subject,
                tokens[index].clone(),
                object,
            );
        }
    }
    let _ = verbs;
    out
}

fn push_definition(
    out: &mut Vec<PatternParse>,
    sentence: &str,
    page: usize,
    pattern: &str,
    subject: String,
    verb: String,
    object: String,
) {
    if subject.is_empty() || object.is_empty() {
        return;
    }
    out.push(PatternParse {
        page,
        sentence: sentence.to_string(),
        pattern: pattern.to_string(),
        subject,
        verb,
        object,
        negative: false,
        roles: BTreeMap::new(),
    });
}

fn relations(
    sentence: &str,
    page: usize,
    tokens: &[String],
    verbs: &BTreeSet<String>,
) -> Vec<PatternParse> {
    let mut out = Vec::new();
    let mut passive = BTreeSet::new();
    if let Some(by) = tokens.iter().position(|token| token == "by")
        && let Some((verb_index, verb)) = tokens[..by]
            .iter()
            .enumerate()
            .rev()
            .find(|(_, token)| verbs.contains(*token))
        && let Some(aux) = tokens[..verb_index]
            .iter()
            .rposition(|token| is_auxiliary(token))
    {
        let subject = phrase(&tokens[..aux], true);
        let object = phrase(&tokens[by + 1..], false);
        if !subject.is_empty() && !object.is_empty() {
            passive.insert(verb_index);
            out.push(PatternParse {
                page,
                sentence: sentence.to_string(),
                pattern: "relation_passive".to_string(),
                subject: subject.clone(),
                verb: verb.clone(),
                object: object.clone(),
                negative: false,
                roles: BTreeMap::from([
                    ("agent".to_string(), object),
                    ("patient".to_string(), subject),
                ]),
            });
        }
    }
    // `X is said to <verb> Y`: an attributed relation. The speech verb is an
    // evidential, not the relation; the infinitival verb is the relation.
    if let Some(to) = tokens.iter().position(|token| token == "to")
        && to > 0
        && matches!(
            tokens[to - 1].as_str(),
            "said" | "reported" | "believed" | "claimed" | "thought" | "known"
        )
        && let Some((verb_index, verb)) = tokens
            .iter()
            .enumerate()
            .skip(to + 1)
            .find(|(_, token)| verbs.contains(*token))
    {
        let speech = to - 1;
        if let Some(aux) = tokens[..speech]
            .iter()
            .rposition(|token| is_auxiliary(token))
        {
            let subject = phrase(&tokens[..aux], true);
            let object = phrase(&tokens[verb_index + 1..], false);
            if !subject.is_empty() && !object.is_empty() {
                out.push(PatternParse {
                    page,
                    sentence: sentence.to_string(),
                    pattern: "relation_reported".to_string(),
                    subject: subject.clone(),
                    verb: verb.clone(),
                    object: object.clone(),
                    negative: false,
                    roles: BTreeMap::from([
                        ("agent".to_string(), subject),
                        ("patient".to_string(), object),
                    ]),
                });
            }
        }
    }

    for (index, verb) in tokens.iter().enumerate() {
        if !verbs.contains(verb)
            || is_auxiliary(verb)
            || is_definition_verb(verb)
            || passive.contains(&index)
        {
            continue;
        }
        if index > 0 && tokens[index - 1] == "to" {
            continue;
        }
        if tokens
            .get(index + 1)
            .is_some_and(|token| is_preposition(token))
            && !tokens[index + 1..].iter().any(|token| is_year(token))
        {
            // A verb followed by a preposition is usually a PP complement
            // (`lives in Paris`, `looked at the moon`), not a graph relation.
            // A following explicit year is a temporal event (`died in 1995`),
            // not a reason to drop the relation.
            continue;
        }
        if index > 0
            && matches!(
                tokens[index - 1].as_str(),
                "was" | "were" | "is" | "are" | "been" | "being"
            )
            && !tokens.iter().any(|token| token == "by")
        {
            continue;
        }
        let subject = phrase(&tokens[..index], true);
        let object = phrase(&tokens[index + 1..], false);
        if subject.is_empty() || object.is_empty() {
            continue;
        }
        out.push(PatternParse {
            page,
            sentence: sentence.to_string(),
            pattern: "relation_active".to_string(),
            subject: subject.clone(),
            verb: verb.clone(),
            object: object.clone(),
            negative: false,
            roles: BTreeMap::from([
                ("agent".to_string(), subject),
                ("patient".to_string(), object),
            ]),
        });
    }
    out
}

fn phrase(tokens: &[String], subject: bool) -> String {
    let mut start = 0usize;
    let mut end = tokens.len();
    while start < end && (stopword(&tokens[start]) || is_determiner(&tokens[start])) {
        start += 1;
    }
    while end > start {
        let token = &tokens[end - 1];
        if (subject && is_auxiliary(token)) || stopword(token) || is_determiner(token) {
            end -= 1;
        } else {
            break;
        }
    }
    tokens[start..end].join(" ")
}

fn window(tokens: &[String], needle: &[&str]) -> Option<usize> {
    if needle.is_empty() || tokens.len() < needle.len() {
        return None;
    }
    (0..=tokens.len() - needle.len()).find(|index| {
        tokens[*index..*index + needle.len()]
            .iter()
            .zip(needle)
            .all(|(a, b)| a == b)
    })
}

fn is_year(token: &str) -> bool {
    let digits: String = token.chars().filter(char::is_ascii_digit).collect();
    digits.len() == 4
        && digits
            .parse::<u32>()
            .is_ok_and(|year| (1900..=2099).contains(&year))
}

fn is_preposition(token: &str) -> bool {
    matches!(
        token,
        "at" | "onto"
            | "to"
            | "with"
            | "in"
            | "on"
            | "for"
            | "from"
            | "behind"
            | "up"
            | "down"
            | "as"
            | "by"
            | "about"
            | "over"
            | "under"
            | "through"
            | "into"
            | "across"
            | "toward"
            | "towards"
    )
}

fn is_definition_verb(token: &str) -> bool {
    matches!(
        token,
        "require"
            | "requires"
            | "depend"
            | "depends"
            | "mean"
            | "means"
            | "define"
            | "defines"
            | "defined"
            | "defining"
    )
}

trait ReplaceFirst {
    fn replace_first(self, prefix: &str) -> String;
}

impl ReplaceFirst for String {
    fn replace_first(self, prefix: &str) -> String {
        self.strip_prefix(prefix)
            .map(str::to_string)
            .unwrap_or(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verbs() -> BTreeSet<String> {
        [
            "possess",
            "possessed",
            "kill",
            "killed",
            "strike",
            "struck",
            "hit",
            "imply",
            "implies",
            "require",
            "requires",
            "depend",
            "depends",
            "mean",
            "means",
            "possess",
            "be",
            "is",
            "are",
            "was",
            "were",
            "been",
            "being",
            "define",
            "defined",
        ]
        .into_iter()
        .map(str::to_string)
        .collect()
    }

    #[test]
    fn copula_defines_a_short_subject_only() {
        let parsed = parse_sentence("Ownership is a set of rules.", 1, &verbs());
        assert!(
            parsed.iter().any(|parse| parse.pattern == "definition"),
            "{parsed:?}"
        );
        // A subordinate clause is not a definiendum.
        let clause = parse_sentence(
            "Because ownership is a new concept, it takes time.",
            1,
            &verbs(),
        );
        assert!(
            clause.iter().all(|parse| parse.pattern != "definition"),
            "{clause:?}"
        );
        // A passive `is <verb>` has no definiens.
        let passive = parse_sentence("Ownership is defined out of the discussion.", 1, &verbs());
        assert!(
            passive.iter().all(|parse| parse.pattern != "definition"),
            "{passive:?}"
        );
    }

    #[test]
    fn plural_copula_defines_a_noun_phrase() {
        let parsed = parse_sentence(
            "Closures are anonymous functions you can save in a variable.",
            1,
            &verbs(),
        );
        assert!(
            parsed
                .iter()
                .any(|parse| parse.pattern == "definition" && parse.subject == "closures"),
            "{parsed:?}"
        );
    }

    #[test]
    fn mean_as_an_adjective_is_not_a_definition() {
        let parsed = parse_sentence(
            "As explained earlier the quantum potential merely represents the mean self-acceleration of the particle.",
            1,
            &verbs(),
        );
        assert!(
            parsed.iter().all(|parse| parse.pattern != "definition"),
            "{parsed:?}"
        );
        // `means` with a short definiendum still is one.
        let parsed = parse_sentence("Process means the primitive notion.", 1, &verbs());
        assert!(
            parsed.iter().any(|parse| parse.pattern == "definition"),
            "{parsed:?}"
        );
    }

    #[test]
    fn active_and_passive_keep_roles() {
        let active = parse_sentence("The Baron possessed Alia.", 79, &verbs());
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].pattern, "relation_active");
        assert_eq!(active[0].subject, "baron");
        assert_eq!(active[0].object, "alia");
        assert_eq!(
            active[0].roles.get("agent").map(String::as_str),
            Some("baron")
        );
        assert_eq!(
            active[0].roles.get("patient").map(String::as_str),
            Some("alia")
        );

        let passive = parse_sentence("Alia was possessed by the Baron.", 79, &verbs());
        assert_eq!(passive.len(), 1);
        assert_eq!(passive[0].pattern, "relation_passive");
        assert_eq!(passive[0].subject, "alia");
        assert_eq!(passive[0].object, "baron");
        assert_eq!(
            passive[0].roles.get("agent").map(String::as_str),
            Some("baron")
        );
        assert_eq!(
            passive[0].roles.get("patient").map(String::as_str),
            Some("alia")
        );
    }

    #[test]
    fn negation_is_negative_and_not_positive() {
        let parses = parse_sentence("A model does not imply truth.", 1, &verbs());
        assert_eq!(parses.len(), 1);
        assert_eq!(parses[0].pattern, "negation");
        assert!(parses[0].negative);
        assert_eq!(parses[0].subject, "model");
        assert_eq!(parses[0].object, "truth");
    }

    #[test]
    fn multiple_definition_cues_keep_multiple_parses() {
        let parses = parse_sentence(
            "A rule requires a proof and the proof depends on a source.",
            1,
            &verbs(),
        );
        let patterns: BTreeSet<&str> = parses.iter().map(|parse| parse.pattern.as_str()).collect();
        assert!(patterns.contains("requires"));
        assert!(patterns.contains("depends_on"));
    }

    #[test]
    fn definitions_are_spanned() {
        let parses = parse_sentence("Process is defined as the primitive notion.", 1, &verbs());
        assert_eq!(parses.len(), 1);
        assert_eq!(parses[0].pattern, "definition");
        assert_eq!(parses[0].subject, "process");
        assert_eq!(parses[0].object, "primitive notion");
        assert_eq!(parses[0].page, 1);
    }
}
