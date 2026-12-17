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
    /// `positive` or `negative`; the predicate is always the positive term.
    pub polarity: String,
    pub sentence: String,
    /// The conversation turn that carries the assertion. The service sets it
    /// from the message index; a `Declared` citation is this turn.
    pub turn: usize,
}

/// A question matched against a declared assertion. `agrees` is false when the
/// question asks the opposite polarity; the declaration then answers "no".
#[derive(Debug, Clone, Copy)]
pub struct SoftMatch<'a> {
    pub assertion: &'a SoftAssertion,
    pub agrees: bool,
}

/// True when the prompt declares an assertion and then asks a yes/no question
/// about it. Surfaces use this to defer to the declared-answer route before
/// prompt-only logic or model inquiries claim the same sentence.
pub fn has_declared_match(question: &str) -> bool {
    let (remaining, _, assertions) = extract_all(question);
    match_question(&remaining, &assertions).is_some()
}

/// The source sentence that states or denies a soft assertion. `negated`
/// distinguishes an observed denial from a known fact; the receipt names both
/// spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredConflict {
    pub sentence: String,
    pub negated: bool,
}

/// A seed asserted for the conversation. It is a session identity, not an
/// observation: the next roll may infer it, and it is never persisted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftSeed {
    pub seed: u64,
    pub sentence: String,
}

impl fmt::Display for SoftSeed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "seed {}", self.seed)
    }
}

impl SoftAssertion {
    /// The normalized subject and predicate keys. The pack compares these
    /// keys, so a surface `The door` and a document `door` are one term.
    pub fn normalized_terms(&self) -> (String, String) {
        (
            normalize_fact(&self.subject),
            normalize_fact(&self.predicate),
        )
    }
}

impl fmt::Display for SoftAssertion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.polarity == "negative" {
            write!(formatter, "{} is not {}", self.subject, self.predicate)
        } else {
            write!(formatter, "{} is {}", self.subject, self.predicate)
        }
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

/// Remove a seed assertion (`Seed 42.`, `the seed is 42`, `roll 2d6 with seed
/// 42`) from `text` and return the number. The assertion is a session identity,
/// not a source fact.
pub fn extract_seed(text: &str) -> (String, Option<SoftSeed>) {
    let lower = text.to_lowercase();
    let Some(at) = word_position(&lower, "seed") else {
        return (text.to_string(), None);
    };
    let after = at + "seed".len();
    let Some((seed, used)) = seed_number(&text[after..]) else {
        return (text.to_string(), None);
    };
    let end = after + used;
    let sentence = text[at..end].trim().to_string();
    let remaining = clean_seed_remnant(&format!("{}{}", &text[..at], &text[end..]));
    (remaining, Some(SoftSeed { seed, sentence }))
}

fn word_position(text: &str, word: &str) -> Option<usize> {
    let mut start = 0usize;
    while let Some(found) = text[start..].find(word) {
        let at = start + found;
        let end = at + word.len();
        let left = text[..at].chars().next_back();
        let right = text[end..].chars().next();
        if left.is_none_or(|ch| !ch.is_alphanumeric())
            && right.is_none_or(|ch| !ch.is_alphanumeric())
        {
            return Some(at);
        }
        start = end;
    }
    None
}

/// In the text after `seed`, skip separators and words like `is`/`to`/`value`,
/// then read a `u64`. Return the value and the offset just past the digits.
fn seed_number(tail: &str) -> Option<(u64, usize)> {
    let bytes = tail.as_bytes();
    let mut at = 0usize;
    for _ in 0..4 {
        while at < bytes.len()
            && matches!(
                bytes[at],
                b' ' | b'\t' | b'\n' | b'\r' | b'=' | b':' | b'.' | b',' | b'!' | b'?'
            )
        {
            at += 1;
        }
        let mut matched = false;
        for word in [
            "is", "to", "of", "the", "a", "an", "set", "use", "using", "with", "value",
        ] {
            let Some(candidate) = tail[at..].get(..word.len()) else {
                continue;
            };
            if candidate.eq_ignore_ascii_case(word)
                && tail[at + word.len()..]
                    .chars()
                    .next()
                    .is_none_or(|ch| !ch.is_alphanumeric())
            {
                at += word.len();
                matched = true;
                break;
            }
        }
        if !matched {
            break;
        }
    }
    while at < bytes.len()
        && matches!(
            bytes[at],
            b' ' | b'\t' | b'\n' | b'\r' | b'=' | b':' | b'.' | b',' | b'!' | b'?'
        )
    {
        at += 1;
    }
    let start = at;
    while at < bytes.len() && bytes[at].is_ascii_digit() {
        at += 1;
    }
    if at == start {
        return None;
    }
    Some((tail[start..at].parse().ok()?, at))
}

fn clean_seed_remnant(text: &str) -> String {
    let trimmed = text.trim_matches(|ch: char| {
        ch.is_whitespace() || matches!(ch, '.' | ',' | ';' | ':' | '!' | '?')
    });
    let mut words: Vec<&str> = trimmed.split_whitespace().collect();
    while words.first().is_some_and(|word| {
        matches!(
            word.to_ascii_lowercase().as_str(),
            "the" | "set" | "use" | "using" | "with" | "a" | "an"
        )
    }) {
        words.remove(0);
    }
    while words.last().is_some_and(|word| {
        matches!(
            word.to_ascii_lowercase().as_str(),
            "the" | "with" | "using" | "set" | "to" | "and" | "a" | "an"
        )
    }) {
        words.pop();
    }
    words.join(" ")
}

/// Match a yes/no question against a soft assertion. This is a surface match,
/// not inference: `Is Germany a fun place?` matches `Germany is a fun place`.
pub fn match_question<'a>(
    question: &str,
    assertions: &'a [SoftAssertion],
) -> Option<SoftMatch<'a>> {
    let question = normalize_question(question);
    for assertion in assertions {
        let subject = normalize_fact(&assertion.subject);
        let predicate = normalize_fact(&assertion.predicate);
        if subject.is_empty() || predicate.is_empty() {
            continue;
        }
        for prefix in ["is ", "are ", "was ", "were "] {
            let Some(rest) = question.strip_prefix(prefix) else {
                continue;
            };
            let Some(rest) = strip_subject(rest, &subject) else {
                continue;
            };
            let (question_negative, rest) = match rest.strip_prefix("not ") {
                Some(rest) => (true, rest),
                None => (false, rest),
            };
            if same_phrase(rest, &predicate) || related_phrase(rest, &predicate) {
                return Some(SoftMatch {
                    assertion,
                    agrees: question_negative == (assertion.polarity == "negative"),
                });
            }
        }
    }
    None
}

/// The assertion a yes/no question names, regardless of polarity. The caller
/// that needs the answer polarity uses `match_question`.
pub fn match_assertion<'a>(
    question: &str,
    assertions: &'a [SoftAssertion],
) -> Option<&'a SoftAssertion> {
    match_question(question, assertions).map(|matched| matched.assertion)
}

/// The source sentence that states or denies the assertion. A `negated`
/// sentence is an observed contradiction; a positive one is a known fact.
/// A soft fact never overrides an existing bank statement.
pub fn conflict(text: &str, assertion: &SoftAssertion) -> Option<DeclaredConflict> {
    let subject = normalize_fact(&assertion.subject);
    let predicate = normalize_fact(&assertion.predicate);
    if subject.is_empty() || predicate.is_empty() {
        return None;
    }
    let forms = [
        (format!("{subject} is {predicate}"), false),
        (format!("{subject} was {predicate}"), false),
        (format!("{subject} are {predicate}"), false),
        (format!("{subject} were {predicate}"), false),
        (format!("{subject} is not {predicate}"), true),
        (format!("{subject} was not {predicate}"), true),
        (format!("{subject} isn't {predicate}"), true),
        (format!("{subject} wasn't {predicate}"), true),
        (format!("{subject} aren't {predicate}"), true),
        (format!("{subject} weren't {predicate}"), true),
        (format!("{subject} is no {predicate}"), true),
    ];
    for sentence in sentences(text) {
        let normalized = normalize_fact(&sentence);
        for (form, negated) in &forms {
            if normalized.contains(form) {
                return Some(DeclaredConflict {
                    sentence: sentence.trim().to_string(),
                    negated: *negated,
                });
            }
        }
    }
    None
}

/// True when the source already states the assertion, its negation, or a
/// conflict. A soft fact never overrides an existing bank statement.
/// Returns `true` when `conflict(text, assertion)` is present.
pub fn known_or_conflict(text: &str, assertion: &SoftAssertion) -> bool {
    conflict(text, assertion).is_some()
}

fn normalize_question(question: &str) -> String {
    question
        .trim()
        .trim_end_matches(['?', '.', '!'])
        .trim()
        .to_lowercase()
        .split_whitespace()
        .filter(|word| !matches!(*word, "a" | "an" | "the"))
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

/// Consume `phrase` from the head of `text`, comparing words by their singular
/// form. Articles are already gone.
fn strip_subject<'a>(text: &'a str, phrase: &str) -> Option<&'a str> {
    let mut rest = text.trim();
    for want in phrase.split_whitespace() {
        let (got, tail) = rest.split_once(' ')?;
        if singular(got) != singular(want) {
            return None;
        }
        rest = tail;
    }
    Some(rest.trim())
}

fn same_phrase(left: &str, right: &str) -> bool {
    let left: Vec<&str> = left.split_whitespace().collect();
    let right: Vec<&str> = right.split_whitespace().collect();
    left.len() == right.len()
        && left
            .iter()
            .zip(&right)
            .all(|(a, b)| singular(a) == singular(b))
}

/// A definition `X is a kind of Y` answers `is X a Y?`, `is X related to Y?`,
/// and `are Xs Ys?` by the class it names. This is lexical containment, not a
/// second reasoner; the assertion is still labelled `user_asserted`.
fn related_phrase(rest: &str, predicate: &str) -> bool {
    let query: Vec<&str> = rest.split_whitespace().collect();
    let class = match query.as_slice() {
        ["related", "to", tail @ ..] => tail,
        ["kind", "of", tail @ ..] => tail,
        other => other,
    };
    if class.is_empty() {
        return false;
    }
    let predicate: Vec<&str> = predicate.split_whitespace().collect();
    let predicate_class = match predicate.as_slice() {
        ["kind", "of", tail @ ..] => tail,
        other => other,
    };
    contains_phrase(predicate_class, class)
}

fn contains_phrase(haystack: &[&str], needle: &[&str]) -> bool {
    needle.len() <= haystack.len()
        && haystack.windows(needle.len()).any(|window| {
            window
                .iter()
                .zip(needle)
                .all(|(a, b)| singular(a) == singular(b))
        })
}

fn singular(word: &str) -> String {
    let word = word.to_lowercase();
    if let Some(stem) = word.strip_suffix("ies")
        && !stem.is_empty()
    {
        return format!("{stem}y");
    }
    if let Some(stem) = word.strip_suffix('s')
        && !stem.is_empty()
        && !stem.ends_with('s')
    {
        return stem.to_string();
    }
    word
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
            let (predicate, polarity) = match predicate.strip_prefix("not ") {
                Some(rest) => (rest.trim().to_string(), "negative"),
                None => (predicate.to_string(), "positive"),
            };
            if predicate.is_empty() {
                continue;
            }
            return Some(SoftAssertion {
                subject: subject.to_string(),
                predicate,
                polarity: polarity.to_string(),
                sentence: clean.to_string(),
                turn: 0,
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
    fn a_definition_answers_article_and_plural_questions() {
        let (_, _, assertions) = extract_all("A FLIPFLIP is a kind of yellow horse.");
        assert_eq!(assertions.len(), 1);
        for question in [
            "Is a flipflip a kind of yellow horse?",
            "Are flipflips related to horses?",
            "Are flipflips horses?",
        ] {
            assert!(
                match_assertion(question, &assertions).is_some(),
                "{question}"
            );
        }
        assert!(match_assertion("Are flipflips related to cats?", &assertions).is_none());
    }

    #[test]
    fn plain_identity_is_conservative() {
        let (_, facts) = extract("Germ is Germany.");
        assert_eq!(facts.len(), 1);
        assert!(extract("Paul is dead.").1.is_empty());
        assert!(extract("Germany is a country.").1.is_empty());
    }

    #[test]
    fn extracts_a_seed_and_leaves_the_roll() {
        for (text, remaining, seed) in [
            ("roll 2d6. Seed 42.", "roll 2d6", 42),
            ("Seed 42. Roll 2d6", "Roll 2d6", 42),
            ("the seed is 42", "", 42),
            ("roll 2d6 with seed = 7", "roll 2d6", 7),
            ("set the seed to 99", "", 99),
        ] {
            let (left, found) = extract_seed(text);
            assert_eq!(left, remaining, "{text}");
            assert_eq!(found.map(|seed| seed.seed), Some(seed), "{text}");
        }
        // The seed of a plant is not a session seed.
        let (left, found) = extract_seed("the seed of the plant is 42");
        assert_eq!(left, "the seed of the plant is 42");
        assert!(found.is_none());
    }
    #[test]
    fn a_denial_is_a_conflict_and_a_statement_is_not() {
        let assertion = SoftAssertion {
            subject: "door".to_string(),
            predicate: "red".to_string(),
            polarity: "positive".to_string(),
            sentence: "The door is red.".to_string(),
            turn: 1,
        };
        let denied = conflict("The door is not red.", &assertion).expect("denied");
        assert!(denied.negated);
        assert_eq!(denied.sentence, "The door is not red.");
        let stated = conflict("The door is red.", &assertion).expect("stated");
        assert!(!stated.negated);
        assert!(conflict("The door is blue.", &assertion).is_none());
    }

    #[test]
    fn a_negative_assertion_keeps_its_polarity_and_answers_the_opposite_question() {
        let (_, _, assertions) = extract_all("The door is not red.");
        assert_eq!(assertions.len(), 1);
        assert_eq!(assertions[0].predicate, "red");
        assert_eq!(assertions[0].polarity, "negative");
        let opposite = match_question("Is the door red?", &assertions).expect("matched");
        assert!(!opposite.agrees);
        let same = match_question("Is the door not red?", &assertions).expect("matched");
        assert!(same.agrees);
        let stated = conflict("The door is red.", &assertions[0]).expect("source");
        assert!(!stated.negated);
    }

}
