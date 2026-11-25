//! Session-scoped soft facts asserted by the user.
//!
//! A soft fact is not observed in a source. It is a temporary identity the
//! user states in the conversation, used to rewrite later questions. It is
//! never upgraded to `Observed` and never persisted.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftFact {
    pub term: String,
    pub expansion: String,
    pub sentence: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftAssertion {
    pub subject: String,
    pub predicate: String,
    pub sentence: String,
}

impl fmt::Display for SoftAssertion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} is {}", self.subject, self.predicate)
    }
}

impl fmt::Display for SoftFact {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} -> {}", self.term, self.expansion)
    }
}

/// Remove asserted identity sentences from `text` and return the remaining
/// question plus the facts. Explicit alias markers are preferred; a plain
/// `X is Y` is accepted only when both sides are single capitalized words.
pub fn extract(text: &str) -> (String, Vec<SoftFact>) {
    let (question, facts, _) = extract_all(text);
    (question, facts)
}

pub fn extract_all(text: &str) -> (String, Vec<SoftFact>, Vec<SoftAssertion>) {
    let mut remaining = Vec::new();
    let mut facts = Vec::new();
    let mut assertions = Vec::new();
    for sentence in sentences(text) {
        if let Some(fact) = parse(&sentence) {
            facts.push(fact);
        } else if let Some(assertion) = parse_assertion(&sentence) {
            assertions.push(assertion);
        } else if !sentence.trim().is_empty() {
            remaining.push(sentence.trim().to_string());
        }
    }
    (remaining.join(" "), facts, assertions)
}

/// Match a yes/no question against a soft assertion. This is a surface match,
/// not inference: `Is Germany a fun place?` matches `Germany is a fun place`.
pub fn match_assertion<'a>(
    question: &str,
    assertions: &'a [SoftAssertion],
) -> Option<&'a SoftAssertion> {
    let question = normalize_question(question);
    for assertion in assertions {
        let subject = normalize_fact(&assertion.subject);
        let predicate = normalize_fact(&assertion.predicate);
        if subject.is_empty() || predicate.is_empty() {
            continue;
        }
        for prefix in ["is ", "are ", "was ", "were "] {
            if let Some(rest) = question.strip_prefix(prefix)
                && let Some(rest) = rest.strip_prefix(&format!("{subject} "))
                && normalize_fact(rest) == predicate
            {
                return Some(assertion);
            }
        }
    }
    None
}

/// True when the source already states the assertion, its negation, or a
/// conflict. A soft fact never overrides an existing bank statement.
pub fn known_or_conflict(text: &str, assertion: &SoftAssertion) -> bool {
    let text = normalize_fact(text);
    let subject = normalize_fact(&assertion.subject);
    let predicate = normalize_fact(&assertion.predicate);
    if subject.is_empty() || predicate.is_empty() {
        return false;
    }
    [
        format!("{subject} is {predicate}"),
        format!("{subject} was {predicate}"),
        format!("{subject} are {predicate}"),
        format!("{subject} were {predicate}"),
        format!("{subject} is not {predicate}"),
        format!("{subject} was not {predicate}"),
        format!("{subject} isn't {predicate}"),
        format!("{subject} wasn't {predicate}"),
        format!("{subject} aren't {predicate}"),
        format!("{subject} weren't {predicate}"),
        format!("{subject} is no {predicate}"),
    ]
    .iter()
    .any(|fact| text.contains(fact))
}

fn normalize_question(question: &str) -> String {
    question
        .trim()
        .trim_end_matches(['?', '.', '!'])
        .trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn normalize_fact(text: &str) -> String {
    let mut words: Vec<String> = text
        .to_lowercase()
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || ch == '\'' {
                ch
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    words.retain(|word| !matches!(word.as_str(), "a" | "an" | "the"));
    words.join(" ")
}

fn parse_assertion(sentence: &str) -> Option<SoftAssertion> {
    if sentence.trim_end().ends_with('?') {
        return None;
    }
    let clean = sentence.trim().trim_end_matches(['.', '!', '?']).trim();
    if clean.is_empty() || clean.len() > 200 {
        return None;
    }
    for marker in [" is ", " are ", " was ", " were "] {
        if let Some((subject, predicate)) = split_at(clean, marker) {
            let subject = trim_word(subject);
            let predicate = trim_word(predicate);
            if subject.is_empty()
                || predicate.is_empty()
                || subject.split_whitespace().count() > 4
                || predicate.split_whitespace().count() > 10
                || !subject.chars().next().is_some_and(char::is_uppercase)
                || is_question_word(subject)
            {
                continue;
            }
            return Some(SoftAssertion {
                subject: subject.to_string(),
                predicate: predicate.to_string(),
                sentence: clean.to_string(),
            });
        }
    }
    None
}

fn is_question_word(subject: &str) -> bool {
    matches!(
        subject.to_lowercase().as_str(),
        "what" | "who" | "whom" | "whose" | "which" | "how" | "when" | "where" | "why"
    )
}

/// Apply facts in order, up to a small bound so a cycle cannot loop.
pub fn apply(text: &str, facts: &[SoftFact]) -> String {
    let mut out = text.to_string();
    for _ in 0..8 {
        let before = out.clone();
        for fact in facts {
            out = replace_phrase(&out, &fact.term, &fact.expansion);
        }
        if out == before {
            break;
        }
    }
    out
}

fn parse(sentence: &str) -> Option<SoftFact> {
    if sentence.trim_end().ends_with('?') {
        return None;
    }
    let clean = sentence.trim().trim_end_matches(['.', '!', '?']).trim();
    if clean.is_empty() || clean.len() > 200 {
        return None;
    }
    for marker in [
        " is short for ",
        " means ",
        " refers to ",
        " is also known as ",
        " is also called ",
        " = ",
    ] {
        if let Some((term, expansion)) = split_at(clean, marker) {
            return fact(term, expansion, clean);
        }
    }
    // Conservative identity: `Germ is Germany`, not `Paul is dead` and not
    // `Germany is a country`.
    if let Some((term, expansion)) = split_at(clean, " is ")
        && single_capitalized(term)
        && single_capitalized(expansion)
    {
        return fact(term, expansion, clean);
    }
    None
}

fn split_at<'a>(text: &'a str, marker: &str) -> Option<(&'a str, &'a str)> {
    let lower = text.to_lowercase();
    let at = lower.find(marker)?;
    let term = text[..at].trim();
    let expansion = text[at + marker.len()..].trim();
    (!term.is_empty() && !expansion.is_empty()).then_some((term, expansion))
}

fn fact(term: &str, expansion: &str, sentence: &str) -> Option<SoftFact> {
    let term = trim_word(term);
    let expansion = trim_word(expansion);
    if term.is_empty() || expansion.is_empty() || term.eq_ignore_ascii_case(expansion) {
        return None;
    }
    if term.split_whitespace().count() > 4 || expansion.split_whitespace().count() > 4 {
        return None;
    }
    Some(SoftFact {
        term: term.to_string(),
        expansion: expansion.to_string(),
        sentence: sentence.to_string(),
    })
}

fn single_capitalized(text: &str) -> bool {
    let mut words = text.split_whitespace();
    let Some(word) = words.next() else {
        return false;
    };
    words.next().is_none()
        && word.chars().next().is_some_and(char::is_uppercase)
        && word
            .chars()
            .all(|ch| ch.is_alphabetic() || ch == '\'' || ch == '-')
}

fn trim_word(text: &str) -> &str {
    text.trim()
        .trim_matches(['"', '\'', '“', '”', '‘', '’', '(', ')', '[', ']'])
        .trim()
}

fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut iter = text.char_indices().peekable();
    while let Some((index, ch)) = iter.next() {
        if matches!(ch, '.' | '!' | '?' | '\n') {
            let next = iter.peek().map(|(_, next)| *next);
            if ch == '\n' || next.is_none() || next.is_some_and(char::is_whitespace) {
                let end = if ch == '\n' {
                    index
                } else {
                    index + ch.len_utf8()
                };
                let sentence = text[start..end].trim();
                if !sentence.is_empty() {
                    out.push(sentence.to_string());
                }
                start = index + ch.len_utf8();
            }
        }
    }
    let tail = text[start..].trim();
    if !tail.is_empty() {
        out.push(tail.to_string());
    }
    out
}

fn replace_phrase(text: &str, term: &str, expansion: &str) -> String {
    let lower_text = text.to_lowercase();
    let lower_term = term.to_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut start = 0usize;
    while let Some(at) = lower_text[start..].find(&lower_term) {
        let at = start + at;
        let end = at + lower_term.len();
        let left = text[..at].chars().next_back();
        let right = text[end..].chars().next();
        if left.is_none_or(|ch| !ch.is_alphanumeric())
            && right.is_none_or(|ch| !ch.is_alphanumeric())
        {
            out.push_str(&text[start..at]);
            out.push_str(expansion);
            start = end;
        } else {
            out.push_str(&text[start..at + lower_term.len()]);
            start = at + lower_term.len();
        }
    }
    out.push_str(&text[start..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_an_alias_and_leaves_the_question() {
        let (question, facts) = extract("What is the capital of Germ? Germ is short for Germany");
        assert_eq!(question, "What is the capital of Germ?");
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].term, "Germ");
        assert_eq!(facts[0].expansion, "Germany");
        assert_eq!(apply(&question, &facts), "What is the capital of Germany?");
    }

    #[test]
    fn extracts_a_question_before_the_fact() {
        let (question, facts) = extract("Who is Pablo? Pablo is short for Paul.");
        assert_eq!(question, "Who is Pablo?");
        assert_eq!(apply(&question, &facts), "Who is Paul?");
    }

    #[test]
    fn applies_a_fact_to_a_later_question() {
        let (_, facts) = extract("Pablo is short for Paul.");
        assert_eq!(apply("Did Pablo die?", &facts), "Did Paul die?");
    }

    #[test]
    fn matches_a_novel_assertion() {
        let (question, _, assertions) =
            extract_all("Germany is a fun place. Is Germany a fun place?");
        assert_eq!(question, "Is Germany a fun place?");
        assert_eq!(assertions.len(), 1);
        let matched = match_assertion(&question, &assertions).expect("match");
        assert_eq!(matched.subject, "Germany");
        assert!(known_or_conflict("Germany is a fun place.", matched));
        assert!(known_or_conflict("Germany is not a fun place.", matched));
        assert!(!known_or_conflict("France is a fun place.", matched));
    }

    #[test]
    fn plain_identity_is_conservative() {
        let (_, facts) = extract("Germ is Germany.");
        assert_eq!(facts.len(), 1);
        assert!(extract("Paul is dead.").1.is_empty());
        assert!(extract("Germany is a country.").1.is_empty());
    }
}
