//! Clause-frame projection over the admitted claim graph.
//!
//! A frame is one admitted clause read as `(pattern, subject, predicate,
//! object, polarity, interval, span)`. The ordinary question surface reads
//! these frames; it does not parse the source a second time.

use crate::frame_pack::FramePack;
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
    pub attribute: Option<String>,
    pub raw_verb: String,
    pub raw_object: String,
    pub page: usize,
    pub sentence: String,
    pub polarity: bool,
    pub year: Option<u32>,
}

pub(crate) fn reply(
    question: &str,
    graph: &GraphReport,
    wordnet: &WordNet,
    document: Option<&str>,
) -> Option<Reply> {
    let parsed = parse_question(question, wordnet)?;
    let pack = FramePack::declared();
    let frames = project_with_document(graph, document, wordnet, &parsed);
    let matched: Vec<&ClauseFrame> = frames
        .iter()
        .filter(|frame| frame.polarity == parsed.polarity)
        .filter(|frame| {
            parsed.answer_subject || subject_matches(&frame.subject, &parsed.subject)
        })
        .filter(|frame| {
            parsed
                .reverse_kind
                .as_deref()
                .is_none_or(|kind| pack.member_of_kind(&frame.subject, kind))
        })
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
                .is_none_or(|attribute| frame_attribute_matches(frame, attribute, pack))
        })
        .filter(|frame| {
            parsed
                .object
                .as_deref()
                .is_none_or(|object| object_matches(frame, object))
        })
        .filter(|frame| parsed.year.is_none_or(|year| frame.year == Some(year)))
        .filter(|frame| !parsed.properties_only || is_property_frame(frame))
        .collect();
    if matched.is_empty() {
        if let Some(kind) = parsed.reverse_kind.as_deref() {
            if !pack.kind_is_declared(kind) {
                return Some(Reply::unknown(
                    question,
                    format!("no declared kind `{kind}` in the frame lexicon"),
                ));
            }
            let predicate = parsed
                .predicate
                .as_deref()
                .map(|predicate| format!(" with predicate `{predicate}`"))
                .unwrap_or_default();
            let object = parsed
                .object
                .as_deref()
                .map(|object| format!(" and object `{object}`"))
                .unwrap_or_default();
            let year = parsed
                .year
                .map(|year| format!(" in {year}"))
                .unwrap_or_default();
            return Some(Reply::unknown(
                question,
                format!("no attested `{kind}`{predicate}{object}{year}"),
            ));
        }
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
        let object = parsed
            .object
            .as_deref()
            .map(|object| format!(" and object `{object}`"))
            .unwrap_or_default();
        let polarity = if parsed.polarity {
            ""
        } else {
            " with negative polarity"
        };
        let year = parsed
            .year
            .map(|year| format!(" in {year}"))
            .unwrap_or_default();
        return Some(Reply::unknown(
            question,
            format!(
                "no attested clause for subject `{}`{predicate}{object}{polarity}{year}",
                parsed.subject
            ),
        ));
    }
    let mut rows: Vec<Row> = matched
        .iter()
        .map(|frame| Row {
            label: if parsed.answer_subject {
                frame.subject.clone()
            } else {
                row_label(frame, parsed.predicate.is_some())
            },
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
    let term = parsed
        .reverse_kind
        .clone()
        .unwrap_or_else(|| parsed.subject.clone());
    let mut reply = Reply::new(question, Verdict::Passages { term, rows });
    reply.notes.push(if parsed.answer_subject {
        "reverse lookup: subject cites the admitted sentence".to_string()
    } else if !parsed.polarity {
        "negative clause: polarity and role cite the admitted sentence".to_string()
    } else if parsed.predicate.is_some() {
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
    object: Option<String>,
    year: Option<u32>,
    polarity: bool,
    properties_only: bool,
    reverse_kind: Option<String>,
    answer_subject: bool,
}

fn parse_question(question: &str, wordnet: &WordNet) -> Option<ParsedQuestion> {
    let lower = question
        .trim()
        .trim_end_matches(['?', '.', '!'])
        .trim()
        .to_lowercase();
    let (lower, year_suffix) = split_year_suffix(&lower);
    let base = |subject: String, predicate: Option<String>, attribute: Option<String>, object: Option<String>, properties_only: bool| {
        ParsedQuestion {
            subject,
            predicate,
            attribute,
            object,
            year: year_suffix,
            polarity: true,
            properties_only,
            reverse_kind: None,
            answer_subject: false,
        }
    };
    // `Which <kind> <verb> <object>?` is a reverse subject lookup over frames.
    if let Some(rest) = lower.strip_prefix("which ") {
        let words: Vec<String> = rest
            .split_whitespace()
            .map(|word| {
                word.trim_matches(|ch: char| !ch.is_alphanumeric())
                    .to_string()
            })
            .filter(|word| !word.is_empty())
            .collect();
        if words.len() < 3 {
            return None;
        }
        let kind = normalize_subject(&words[0]);
        let predicate = wordnet.inflected_lemma(&words[1]);
        let object = normalize_subject(&words[2..].join(" "));
        if kind.is_empty() || predicate.is_empty() || object.is_empty() {
            return None;
        }
        return Some(ParsedQuestion {
            subject: String::new(),
            predicate: Some(predicate),
            attribute: None,
            object: Some(object),
            year: year_suffix,
            polarity: true,
            properties_only: false,
            reverse_kind: Some(kind),
            answer_subject: true,
        });
    }
    let wh_prefix = ["what does ", "what do ", "what did "]
        .iter()
        .find_map(|prefix| lower.strip_prefix(prefix));
    if let Some(rest) = wh_prefix
        && let Some((subject, object)) = rest.split_once(" do to ")
    {
        let subject = normalize_subject(subject);
        let object = normalize_subject(object);
        if !subject.is_empty() && !object.is_empty() {
            return Some(ParsedQuestion {
                subject,
                predicate: None,
                attribute: None,
                object: Some(object),
                year: year_suffix,
                polarity: true,
                properties_only: false,
                reverse_kind: None,
                answer_subject: false,
            });
        }
    }
    let rest_owned: String;
    let rest = if let Some(rest) = wh_prefix {
        rest_owned = rest.to_string();
        rest_owned.as_str()
    } else if let Some(rest) = lower
        .strip_prefix("what is the state of ")
        .or_else(|| lower.strip_prefix("what is the condition of "))
        .or_else(|| lower.strip_prefix("what are the properties of "))
        .or_else(|| lower.strip_prefix("what are the states of "))
        .or_else(|| lower.strip_prefix("what are the attributes of "))
    {
        let subject = normalize_subject(rest);
        return (!subject.is_empty()).then(|| base(subject, None, None, None, true));
    } else if let Some(rest) = lower.strip_prefix("what is ") {
        if let Some(tail) = rest.strip_suffix(" like") {
            let subject = normalize_subject(tail);
            return (!subject.is_empty()).then(|| base(subject, None, None, None, true));
        }
        if let Some((attribute, subject)) = rest.split_once(" of ") {
            let attribute = normalize_subject(attribute);
            let subject = normalize_subject(subject);
            return (!attribute.is_empty() && !subject.is_empty())
                .then(|| base(subject, None, Some(attribute), None, true));
        }
        return None;
    } else {
        let rest = lower.strip_prefix("what ")?;
        let (attribute, subject) = rest.split_once(" is ")?;
        let attribute = normalize_subject(attribute);
        let subject = normalize_subject(subject);
        if attribute.is_empty() || subject.is_empty() {
            return None;
        }
        return Some(base(subject, None, Some(attribute), None, true));
    };
    let mut words: Vec<String> = rest
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|ch: char| !ch.is_alphanumeric())
                .to_string()
        })
        .filter(|word| !word.is_empty())
        .collect();
    let mut polarity = true;
    words.retain(|word| {
        if matches!(word.as_str(), "not" | "never" | "n't") {
            polarity = false;
            false
        } else {
            true
        }
    });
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
        object: None,
        year: year_suffix,
        polarity,
        properties_only: false,
        reverse_kind: None,
        answer_subject: false,
    })
}

/// Peel a trailing `[in] YYYY` year from a question surface.
fn split_year_suffix(text: &str) -> (String, Option<u32>) {
    let mut words: Vec<String> = text.split_whitespace().map(str::to_string).collect();
    let mut year = None;
    if words.len() >= 2
        && words
            .last()
            .is_some_and(|word| word.len() == 4 && word.chars().all(|ch| ch.is_ascii_digit()))
        && let Ok(value) = words[words.len() - 1].parse::<u32>()
        && (1900..=2100).contains(&value)
    {
        year = Some(value);
        words.pop();
        if words.last().is_some_and(|word| word == "in") {
            words.pop();
        }
    }
    (words.join(" "), year)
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
    let pack = FramePack::declared();
    let frame = pack.canonical(&normalize_phrase(frame_subject));
    let wanted = pack.canonical(&normalize_phrase(question_subject));
    if frame.is_empty() || wanted.is_empty() {
        return false;
    }
    frame == wanted
        || format!(" {frame} ").contains(&format!(" {wanted} "))
        || format!(" {wanted} ").contains(&format!(" {frame} "))
}

fn frame_attribute_matches(frame: &ClauseFrame, attribute: &str, pack: &FramePack) -> bool {
    let attribute = normalize_phrase(attribute);
    if attribute.is_empty() {
        return false;
    }
    if frame
        .attribute
        .as_deref()
        .is_some_and(|declared| normalize_phrase(declared) == attribute)
    {
        return true;
    }
    if pack.attribute_of_predicate(&frame.predicate) == Some(attribute.as_str()) {
        return true;
    }
    let raw_object = normalize_phrase(&frame.raw_object);
    let object = normalize_phrase(&frame.object);
    let raw_verb = normalize_phrase(&frame.raw_verb);
    let first = raw_object.split_whitespace().next().unwrap_or("");
    if pack.value_has_attribute(&raw_object, &attribute)
        || pack.value_has_attribute(&object, &attribute)
        || pack.value_has_attribute(first, &attribute)
    {
        return true;
    }
    // A value clause parsed with the adjective inside the verb (`is green in
    // 2021` -> verb `is green`, object `in 2021`) maps each declared token.
    raw_object
        .split_whitespace()
        .chain(raw_verb.split_whitespace())
        .any(|word| {
            word == attribute || pack.value_has_attribute(word, &attribute)
        })
}

fn object_matches(frame: &ClauseFrame, object: &str) -> bool {
    let pack = FramePack::declared();
    let wanted = pack.canonical(&normalize_phrase(object));
    if wanted.is_empty() {
        return false;
    }
    [&frame.raw_object, &frame.object].iter().any(|candidate| {
        let frame = pack.canonical(&normalize_phrase(candidate));
        frame == wanted
            || format!(" {frame} ").contains(&format!(" {wanted} "))
    })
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
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    for claim in graph
        .claims
        .iter()
        .filter(|claim| claim.status == "admitted")
    {
        for frame in frames_from_claim(claim, wordnet) {
            if seen.insert((frame.id.clone(), frame.predicate.clone())) {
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
        if !frame.subject.is_empty() && seen.insert((frame.id.clone(), frame.predicate.clone())) {
            frames.push(frame);
        }
    }
    frames
}

/// The content tokens a matching frame's sentence must contain. A subject
/// match may use a frame subject contained in the wanted phrase (`france` in
/// `capital of france`), so any content token is enough; an object match
/// requires the whole wanted phrase, so every content token is required.
fn question_match_tokens(parsed: &ParsedQuestion) -> Option<(&'static str, Vec<String>)> {
    let (phrase, mode) = if !parsed.subject.is_empty() {
        (&parsed.subject, "any")
    } else if let Some(object) = &parsed.object {
        (object, "all")
    } else {
        return None;
    };
    let tokens: Vec<String> = normalize_phrase(phrase)
        .split_whitespace()
        .filter(|token| token.len() >= 2 && !crate::reader::stopword(token))
        .map(str::to_string)
        .collect();
    (!tokens.is_empty()).then_some((mode, tokens))
}

/// Whether a document can contain a frame matching the parsed question's
/// subject (or object for a reverse lookup). A frame's subject/object comes
/// from the document sentence, so no matching token in the text means no
/// matching frame; skipping the full-document parse is exact.
fn document_may_match_question(document: &str, parsed: &ParsedQuestion) -> bool {
    let Some((mode, tokens)) = question_match_tokens(parsed) else {
        return true;
    };
    let lower = document.to_lowercase();
    if mode == "all" {
        tokens.iter().all(|token| lower.contains(token))
    } else {
        tokens.iter().any(|token| lower.contains(token))
    }
}

fn sentence_may_match_question(sentence: &str, parsed: &ParsedQuestion) -> bool {
    let Some((mode, tokens)) = question_match_tokens(parsed) else {
        return true;
    };
    let lower = sentence.to_lowercase();
    if mode == "all" {
        tokens.iter().all(|token| lower.contains(token))
    } else {
        tokens.iter().any(|token| lower.contains(token))
    }
}

fn frame_verbs(wordnet: &WordNet) -> std::collections::BTreeSet<String> {
    let mut verbs = wordnet.verb_forms().clone();
    for lemma in wordnet.verb_lemmas() {
        for form in crate::cues::forms(lemma) {
            verbs.insert(form);
        }
    }
    verbs
}

/// Project the compact graph frames plus explicit negative clauses from the
/// document text. The compact graph drops most negative rows, so the same
/// pattern parser projects that polarity from the source once per question.
fn project_with_document(
    graph: &GraphReport,
    document: Option<&str>,
    wordnet: &WordNet,
    parsed: &ParsedQuestion,
) -> Vec<ClauseFrame> {
    let mut frames = project(graph, wordnet);
    let Some(document) = document else {
        return frames;
    };
    if !document_may_match_question(document, parsed) {
        return frames;
    }
    let mut seen: std::collections::BTreeSet<(usize, String, String, String, String, bool)> =
        frames
            .iter()
            .map(|frame| {
                (
                    frame.page,
                    frame.sentence.clone(),
                    frame.subject.clone(),
                    frame.predicate.clone(),
                    frame.object.clone(),
                    frame.polarity,
                )
            })
            .collect();
    for frame in project_document_matching(document, wordnet, parsed) {
        if frame.polarity && frame.attribute.is_none() {
            continue;
        }
        if seen.insert((
            frame.page,
            frame.sentence.clone(),
            frame.subject.clone(),
            frame.predicate.clone(),
            frame.object.clone(),
            frame.polarity,
        )) {
            frames.push(frame);
        }
    }
    frames
}

/// Project only the document sentences that can produce a frame matching
/// `parsed`. The pages and sentences are still split by the reader's one
/// segmenter; only the sentence scan is narrowed to candidates, so a 7 MB
/// dictionary does not parse its whole contents to answer one capital
/// question. The parser and frame projection are the same as
/// `project_document`, so the returned frames agree on every matched
/// sentence.
fn project_document_matching(
    text: &str,
    wordnet: &WordNet,
    parsed: &ParsedQuestion,
) -> Vec<ClauseFrame> {
    let verbs = frame_verbs(wordnet);
    let mut parses = Vec::new();
    for page in crate::reader::pages(text) {
        if !document_may_match_question(&page.text, parsed) {
            continue;
        }
        for sentence in crate::reader::sentences(&page.text) {
            if !sentence_may_match_question(&sentence, parsed) {
                continue;
            }
            parses.extend(crate::patterns::parse_sentence_with_wordnet(
                &sentence,
                page.number,
                &verbs,
                wordnet,
            ));
        }
    }
    frames_from_parses(&parses, wordnet)
}

pub(crate) fn project_scoped(
    _graph: &GraphReport,
    document: &str,
    wordnet: &WordNet,
) -> Vec<ClauseFrame> {
    project_document(document, wordnet)
}

/// Project every admitted clause in a document, including explicit negative
/// clauses (`The liver is not brown.`) that the compact claim graph does not
/// retain. The existing pattern parse is the only parser; no second grammar.
pub(crate) fn project_document(text: &str, wordnet: &WordNet) -> Vec<ClauseFrame> {
    let verbs = frame_verbs(wordnet);
    let parses = crate::patterns::parse_text_with_wordnet(text, &verbs, wordnet);
    frames_from_parses(&parses, wordnet)
}

fn frames_from_parses(
    parses: &[crate::patterns::PatternParse],
    wordnet: &WordNet,
) -> Vec<ClauseFrame> {
    let mut frames = Vec::new();
    for (index, parse) in parses.iter().enumerate() {
        if parse
            .roles
            .get("tier")
            .is_some_and(|tier| tier == "candidate")
        {
            continue;
        }
        let subject = normalize_phrase(&parse.subject);
        let raw_object = parse.object.trim().to_lowercase();
        let raw_verb = parse.verb.trim().to_lowercase();
        let object = normalize_phrase(&raw_object);
        if subject.is_empty() || object.is_empty() {
            continue;
        }
        frames.push(ClauseFrame {
            id: format!("f_{}", index + 1),
            pattern: parse.pattern.clone(),
            subject,
            predicate: predicate_lemma(&raw_verb, wordnet),
            object,
            attribute: parse.roles.get("attribute").cloned(),
            raw_verb,
            raw_object,
            page: parse.page,
            sentence: parse.sentence.clone(),
            polarity: !parse.negative,
            year: extract_year(&parse.sentence),
        });
    }
    frames
}

fn frame_from_event(event: &EventRow, wordnet: &WordNet) -> ClauseFrame {
    let pack = FramePack::declared();
    let canonical_roles: Vec<(String, String)> = event
        .roles
        .iter()
        .map(|(role, value)| (pack.role(role), normalize_phrase(value)))
        .collect();
    let subject = canonical_roles
        .iter()
        .find(|(role, _)| matches!(role.as_str(), "agent" | "patient"))
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    let object = canonical_roles
        .iter()
        .find(|(role, value)| {
            !matches!(role.as_str(), "agent" | "frame" | "voice" | "tier") && *value != subject
        })
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    ClauseFrame {
        id: event.id.clone(),
        pattern: format!("event:{}", event.voice),
        subject,
        predicate: wordnet.inflected_lemma(&event.kind),
        object: object.clone(),
        attribute: None,
        raw_verb: event.kind.clone(),
        raw_object: object.clone(),
        page: event.page,
        sentence: event.sentence.clone(),
        polarity: true,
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
        attribute: None,
        raw_verb: raw_verb.clone(),
        raw_object: raw_object.clone(),
        page: claim.page,
        sentence: claim.sentence.clone(),
        polarity: true,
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
                        attribute: None,
                        raw_verb: token.to_string(),
                        raw_object: tail,
                        page: claim.page,
                        sentence: claim.sentence.clone(),
                        polarity: true,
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
    fn document_projection_keeps_negative_and_relation_frames() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wn");
        let frames = project_document(
            "=== page 1 ===\nThe kidney filters urine.\nThe liver is not brown.\n",
            &wordnet,
        );
        assert!(
            frames
                .iter()
                .any(|frame| frame.subject == "kidney" && frame.predicate == "filter"),
            "{frames:?}"
        );
        assert!(
            frames
                .iter()
                .any(|frame| frame.subject == "liver" && !frame.polarity),
            "{frames:?}"
        );
    }

    #[test]
    fn frame_pack_maps_copular_value_to_attribute() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wn");
        let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/natural/holdout.md")).expect("holdout");
        let index = crate::index::build(&text, None);
        let graph = crate::graph::build(&text, &index, &wordnet);
        let reply = reply("What color is the liver?", &graph, &wordnet, Some(&text)).expect("reply");
        assert_eq!(reply.outcome(), crate::query::Outcome::Answered, "{reply}");
        assert!(reply.to_string().contains("is green"), "{}", reply);
    }

    #[test]
    fn years_are_four_digit_numbers_in_range() {
        assert_eq!(extract_year("The liver is healthy in 2020."), Some(2020));
        assert_eq!(extract_year("The liver weighs 1.5 kg."), None);
        assert_eq!(extract_year("Section 2024 covers it."), Some(2024));
    }
}
