//! Clause-frame projection over the admitted claim graph.
//!
//! A frame is one admitted clause read as `(pattern, subject, predicate,
//! object, polarity, interval, span)`. The ordinary question surface reads
//! these frames; it does not parse the source a second time.

use crate::graph::{ClaimRow, EventRow, GraphReport};
use crate::query::reply::{Reply, Row, Verdict};
use crate::wordnet::WordNet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClauseFrame {
    pub id: String,
    pub pattern: String,
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub raw_verb: String,
    pub raw_object: String,
    pub page: usize,
    pub sentence: String,
    pub year: Option<u32>,
}

pub(crate) fn reply(question: &str, graph: &GraphReport, wordnet: &WordNet) -> Option<Reply> {
    let parsed = parse_question(question, wordnet)?;
    let frames = project(graph, wordnet);
    let matched: Vec<&ClauseFrame> = frames
        .iter()
        .filter(|frame| subject_matches(&frame.subject, &parsed.subject))
        .filter(|frame| {
            parsed
                .predicate
                .as_deref()
                .is_none_or(|predicate| predicate_matches(frame, predicate, wordnet))
        })
        .filter(|frame| {
            parsed
                .attribute
                .as_deref()
                .is_none_or(|attribute| frame_attribute_matches(frame, attribute))
        })
        .filter(|frame| parsed.year.is_none_or(|year| frame.year == Some(year)))
        .filter(|frame| !parsed.properties_only || is_property_frame(frame))
        .collect();
    if matched.is_empty() {
        if let Some(attribute) = parsed.attribute.as_deref() {
            let available: Vec<String> = frames
                .iter()
                .filter(|frame| subject_matches(&frame.subject, &parsed.subject))
                .filter(|frame| is_property_frame(frame))
                .map(|frame| {
                    if frame.raw_object.is_empty() {
                        frame.raw_verb.clone()
                    } else {
                        format!("{} {}", frame.raw_verb, frame.raw_object)
                    }
                })
                .collect();
            let suffix = if available.is_empty() {
                String::new()
            } else {
                format!("; attested properties: {}", available.join(", "))
            };
            return Some(Reply::unknown(
                question,
                format!(
                    "no attested property `{attribute}` for subject `{}`{suffix}",
                    parsed.subject
                ),
            ));
        }
        let predicate = parsed
            .predicate
            .as_deref()
            .map(|predicate| format!(" with predicate `{predicate}`"))
            .unwrap_or_default();
        let year = parsed
            .year
            .map(|year| format!(" in {year}"))
            .unwrap_or_default();
        return Some(Reply::unknown(
            question,
            format!(
                "no attested clause for subject `{}`{predicate}{year}",
                parsed.subject
            ),
        ));
    }
    let mut rows: Vec<Row> = matched
        .iter()
        .map(|frame| Row {
            label: row_label(frame, parsed.predicate.is_some()),
            page: frame.page,
            sentence: crate::ledger::clean(&frame.sentence),
            proof: Some(frame.id.clone()),
        })
        .collect();
    rows.sort_by(|left, right| {
        left.page
            .cmp(&right.page)
            .then_with(|| left.label.cmp(&right.label))
    });
    let term = parsed.subject.clone();
    let mut reply = Reply::new(question, Verdict::Passages { term, rows });
    reply.notes.push(if parsed.predicate.is_some() {
        "event clause: predicate and role cite the admitted sentence".to_string()
    } else {
        "attested clauses for the subject; not a definition".to_string()
    });
    Some(reply)
}

fn row_label(frame: &ClauseFrame, specific: bool) -> String {
    if specific {
        if frame.raw_object.is_empty() {
            frame.subject.clone()
        } else {
            frame.raw_object.clone()
        }
    } else if frame.raw_object.is_empty() {
        frame.raw_verb.clone()
    } else {
        format!("{} {}", frame.raw_verb, frame.raw_object)
    }
}

struct ParsedQuestion {
    subject: String,
    predicate: Option<String>,
    attribute: Option<String>,
    year: Option<u32>,
    properties_only: bool,
}

fn parse_question(question: &str, wordnet: &WordNet) -> Option<ParsedQuestion> {
    let lower = question
        .trim()
        .trim_end_matches(['?', '.', '!'])
        .trim()
        .to_lowercase();
    let rest = if let Some(rest) = lower
        .strip_prefix("what does ")
        .or_else(|| lower.strip_prefix("what do "))
        .or_else(|| lower.strip_prefix("what did "))
    {
        rest
    } else if let Some(rest) = lower
        .strip_prefix("what is the state of ")
        .or_else(|| lower.strip_prefix("what is the condition of "))
        .or_else(|| lower.strip_prefix("what are the properties of "))
        .or_else(|| lower.strip_prefix("what are the states of "))
        .or_else(|| lower.strip_prefix("what are the attributes of "))
    {
        let subject = normalize_subject(rest);
        return (!subject.is_empty()).then_some(ParsedQuestion {
            subject,
            predicate: None,
            attribute: None,
            year: None,
            properties_only: true,
        });
    } else if let Some(rest) = lower.strip_prefix("what is ") {
        if let Some(tail) = rest.strip_suffix(" like") {
            let subject = normalize_subject(tail);
            return (!subject.is_empty()).then_some(ParsedQuestion {
                subject,
                predicate: None,
                attribute: None,
                year: None,
                properties_only: true,
            });
        }
        if let Some((attribute, subject)) = rest.split_once(" of ") {
            let attribute = normalize_phrase(attribute);
            let subject = normalize_subject(subject);
            return (!attribute.is_empty() && !subject.is_empty()).then_some(ParsedQuestion {
                subject,
                predicate: None,
                attribute: Some(attribute),
                year: None,
                properties_only: true,
            });
        }
        return None;
    } else {
        let rest = lower.strip_prefix("what ")?;
        let (attribute, subject) = rest.split_once(" is ")?;
        let attribute = normalize_phrase(attribute);
        let subject = normalize_subject(subject);
        if attribute.is_empty() || subject.is_empty() {
            return None;
        }
        return Some(ParsedQuestion {
            subject,
            predicate: None,
            attribute: Some(attribute),
            year: None,
            properties_only: true,
        });
    };
    let mut words: Vec<String> = rest
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|ch: char| !ch.is_alphanumeric())
                .to_string()
        })
        .filter(|word| !word.is_empty())
        .collect();
    let mut year = None;
    if words.len() >= 2
        && words
            .last()
            .is_some_and(|word| word.len() == 4 && word.chars().all(|ch| ch.is_ascii_digit()))
        && let Ok(value) = words[words.len() - 1].parse::<u32>()
    {
        year = Some(value);
        words.pop();
        if words.last().is_some_and(|word| word == "in") {
            words.pop();
        }
    }
    let last = words.pop()?;
    let (subject_words, predicate) = if matches!(last.as_str(), "do" | "does" | "did") {
        (words, None)
    } else {
        let predicate = wordnet.inflected_lemma(&last);
        (words, Some(predicate))
    };
    let subject = normalize_subject(&subject_words.join(" "));
    (!subject.is_empty()).then_some(ParsedQuestion {
        subject,
        predicate,
        attribute: None,
        year,
        properties_only: false,
    })
}

fn normalize_phrase(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|ch| if ch.is_alphanumeric() { ch } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn normalize_subject(text: &str) -> String {
    let mut phrase = normalize_phrase(text);
    for article in ["the ", "a ", "an ", "this ", "that "] {
        if let Some(rest) = phrase.strip_prefix(article) {
            phrase = rest.to_string();
            break;
        }
    }
    phrase
}

fn subject_matches(frame_subject: &str, question_subject: &str) -> bool {
    let frame = normalize_phrase(frame_subject);
    let wanted = normalize_phrase(question_subject);
    frame == wanted
        || format!(" {frame} ").contains(&format!(" {wanted} "))
        || format!(" {wanted} ").contains(&format!(" {frame} "))
}

fn frame_attribute_matches(frame: &ClauseFrame, attribute: &str) -> bool {
    let attribute = normalize_phrase(attribute);
    !attribute.is_empty()
        && (normalize_phrase(&frame.raw_object)
            .split_whitespace()
            .any(|word| word == attribute)
            || normalize_phrase(&frame.raw_verb)
                .split_whitespace()
                .any(|word| word == attribute))
}

fn is_property_frame(frame: &ClauseFrame) -> bool {
    if frame.pattern == "definition" {
        return false;
    }
    matches!(
        frame.pattern.as_str(),
        "property" | "value" | "state" | "instance"
    ) || frame.raw_verb.starts_with("is ")
        || matches!(
            frame.raw_verb.as_str(),
            "is" | "are" | "was" | "were" | "be" | "been" | "being"
        )
}

fn predicate_matches(frame: &ClauseFrame, question_predicate: &str, wordnet: &WordNet) -> bool {
    let wanted = wordnet.inflected_lemma(question_predicate);
    let frame_predicate = frame.predicate.to_lowercase();
    if frame_predicate == wanted || frame_predicate == question_predicate {
        return true;
    }
    let forms = crate::query::requirement::predicate_forms(&frame_predicate);
    forms
        .iter()
        .any(|form| form == &wanted || form == question_predicate)
}

fn project(graph: &GraphReport, wordnet: &WordNet) -> Vec<ClauseFrame> {
    let mut frames = Vec::new();
    for claim in graph
        .claims
        .iter()
        .filter(|claim| claim.status == "admitted")
    {
        for frame in frames_from_claim(claim, wordnet) {
            if !frames.iter().any(|known: &ClauseFrame| {
                known.id == frame.id && known.predicate == frame.predicate
            }) {
                frames.push(frame);
            }
        }
    }
    for event in graph
        .events
        .iter()
        .filter(|event| event.status == "admitted")
    {
        let frame = frame_from_event(event, wordnet);
        if !frame.subject.is_empty()
            && !frames.iter().any(|known: &ClauseFrame| {
                known.id == frame.id && known.predicate == frame.predicate
            })
        {
            frames.push(frame);
        }
    }
    frames
}

fn frame_from_event(event: &EventRow, wordnet: &WordNet) -> ClauseFrame {
    let subject = event
        .roles
        .get("agent")
        .or_else(|| event.roles.get("subject"))
        .or_else(|| event.roles.get("patient"))
        .map(|value| normalize_phrase(value))
        .unwrap_or_default();
    let object = event
        .roles
        .iter()
        .find(|(role, value)| {
            !matches!(
                role.as_str(),
                "agent" | "subject" | "frame" | "voice" | "tier"
            ) && normalize_phrase(value) != subject
        })
        .map(|(_, value)| normalize_phrase(value))
        .unwrap_or_default();
    ClauseFrame {
        id: event.id.clone(),
        pattern: format!("event:{}", event.voice),
        subject,
        predicate: wordnet.inflected_lemma(&event.kind),
        object: object.clone(),
        raw_verb: event.kind.clone(),
        raw_object: object.clone(),
        page: event.page,
        sentence: event.sentence.clone(),
        year: extract_year(&event.sentence),
    }
}

fn frames_from_claim(claim: &ClaimRow, wordnet: &WordNet) -> Vec<ClauseFrame> {
    let year = extract_year(&claim.sentence);
    let mut out = Vec::new();
    let subject = normalize_phrase(&claim.subject);
    let raw_verb = claim.verb.trim().to_lowercase();
    let mut raw_object = claim.object.trim().to_lowercase();
    if let Some((_, rest)) = raw_verb.split_once(' ') {
        let rest = rest.trim();
        if raw_object == rest {
            raw_object.clear();
        } else if let Some(tail) = raw_object.strip_prefix(rest) {
            raw_object = tail.trim().to_string();
        }
    }
    if raw_object.len() == 4
        && raw_object.chars().all(|ch| ch.is_ascii_digit())
        && claim
            .sentence
            .to_lowercase()
            .contains(&format!("in {raw_object}"))
    {
        raw_object = format!("in {raw_object}");
    }
    let predicate = predicate_lemma(&raw_verb, wordnet);
    out.push(ClauseFrame {
        id: claim.id.clone(),
        pattern: claim.pattern.clone(),
        subject: subject.clone(),
        predicate,
        object: normalize_phrase(&raw_object),
        raw_verb: raw_verb.clone(),
        raw_object: raw_object.clone(),
        page: claim.page,
        sentence: claim.sentence.clone(),
        year,
    });
    // A coordinated active predicate (`X filters blood and excretes urine`)
    // may be projected as one claim with the first predicate inside the
    // subject. Project the first predicate from the same admitted clause so
    // both question predicates cite the one sentence.
    if claim.pattern == "rule" && claim.sentence.contains(" and ") {
        let subject_tokens: Vec<&str> = subject.split_whitespace().collect();
        if subject_tokens.len() >= 3 {
            for (at, token) in subject_tokens.iter().enumerate().skip(1) {
                let lemma = wordnet.inflected_lemma(token);
                if wordnet.verb_lemmas().contains(&lemma)
                    && !matches!(
                        lemma.as_str(),
                        "be" | "have" | "do" | "say" | "make" | "get" | "see"
                    )
                {
                    let head = subject_tokens[..at].join(" ");
                    let tail = subject_tokens[at + 1..].join(" ");
                    if head.is_empty() || tail.is_empty() {
                        continue;
                    }
                    out.push(ClauseFrame {
                        id: format!("{}#coordinated", claim.id),
                        pattern: claim.pattern.clone(),
                        subject: head,
                        predicate: lemma,
                        object: tail.clone(),
                        raw_verb: token.to_string(),
                        raw_object: tail,
                        page: claim.page,
                        sentence: claim.sentence.clone(),
                        year,
                    });
                    // The admitted claim's own predicate shares the same head
                    // subject when the subject phrase carried the first verb.
                    if let Some(last) = out.first_mut()
                        && last.id == claim.id
                    {
                        last.subject = subject_tokens[..at].join(" ");
                    }
                    break;
                }
            }
        }
    }
    out
}

fn predicate_lemma(raw_verb: &str, wordnet: &WordNet) -> String {
    let first = raw_verb.split_whitespace().next().unwrap_or(raw_verb);
    if matches!(
        first,
        "is" | "are" | "was" | "were" | "be" | "been" | "being"
    ) {
        return "be".to_string();
    }
    wordnet.inflected_lemma(first)
}

fn extract_year(text: &str) -> Option<u32> {
    text.split_whitespace().find_map(|word| {
        let digits: String = word.chars().filter(|ch| ch.is_ascii_digit()).collect();
        if digits.len() != 4 {
            return None;
        }
        let year = digits.parse::<u32>().ok()?;
        (1900..=2100).contains(&year).then_some(year)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subject_comparison_is_exact_on_words() {
        assert!(subject_matches("liver", "the liver"));
        assert!(subject_matches("the kidney", "kidney"));
        assert!(!subject_matches("liver", "kidneys"));
    }

    #[test]
    fn years_are_four_digit_numbers_in_range() {
        assert_eq!(extract_year("The liver is healthy in 2020."), Some(2020));
        assert_eq!(extract_year("The liver weighs 1.5 kg."), None);
        assert_eq!(extract_year("Section 2024 covers it."), Some(2024));
    }
}
