//! The state-consistency engine: read a document into state attributions and
//! relations, then apply one law over polarity, antonymy, and time.
//!
//! A *fact* says a subject is (or is not) in a state; an *event* says a subject
//! entered a state at a time; a *relation* says a subject did something, and
//! feeds only the narrative-contrast note. Contradiction is a subject required
//! to be in a state that a prior event ended, or in a state and its negation.
//! Event meaning lives in [`crate::state`]; the algebra knows only states,
//! antonymy, years, and one existence state.

use std::collections::{BTreeMap, BTreeSet};

use crate::functions;
use crate::index::Roster;
use crate::query::reply::{
    ConsistencyKind, Contrast, Evidence, Inconsistency, NumericConflict, Reply, Scope,
    TemporalConflict, Verdict,
};
use crate::state;
use crate::wordnet::WordNet;

/// A claim's identity: `(subject, predicate, complement)`, where the predicate
/// is a state or a verb lemma and the complement distinguishes `married in
/// 1995` from `married in 1999`.
type Claim = (String, String, String);

struct Fact {
    subject: String,
    state: String,
    polarity: bool,
    year: Option<u32>,
    /// A prepositional or version qualifier (`in HTML 4.01`, `in the body`).
    /// A scoped claim is not compared with an unscoped or differently scoped
    /// one: the qualifier may be the reason both hold.
    scope: Option<String>,
    /// `330 metres tall`: a measured property, compared only with the same
    /// unit and the same property.
    measurement: Option<Measurement>,
    /// `some bats` is not `bats`: a quantified subject has a different scope.
    quantifier: Option<String>,
    /// `the largest hot desert` compares a subclass with `the largest
    /// desert`; different comparison classes are not one proposition.
    class_scope: Option<String>,
    page: usize,
    sentence: String,
}

#[derive(Debug, Clone, PartialEq)]
struct Measurement {
    value: rheo_math::exact::Exact,
    unit: String,
    /// The word after the unit (`tall`, `wide`), empty when absent.
    property: String,
}

struct Event {
    subject: String,
    result: String,
    verb: String,
    year: Option<u32>,
    page: usize,
    sentence: String,
}

struct Relation {
    subject: String,
    verb: String,
    object: String,
    page: usize,
    sentence: String,
}

/// The claims read from a document, split by what the algebra needs.
struct Reading {
    facts: Vec<Fact>,
    events: Vec<Event>,
    relations: Vec<Relation>,
    claims: BTreeSet<Claim>,
}

impl Reading {
    fn new() -> Self {
        Self {
            facts: Vec::new(),
            events: Vec::new(),
            relations: Vec::new(),
            claims: BTreeSet::new(),
        }
    }
}

struct Requirement {
    subject: String,
    state: String,
    label: String,
    year: u32,
    page: usize,
    sentence: String,
}

pub fn check(
    question: &str,
    document: Option<&str>,
    scope: &Scope,
    wordnet: &WordNet,
    roster: Option<&Roster>,
    kind: ConsistencyKind,
) -> Result<Reply, String> {
    let Some(document) = document else {
        return Ok(
            Reply::unknown(question, "consistency needs the document text").at(scope.clone()),
        );
    };
    let verbs = verb_set(wordnet);
    let scope = document_scope(document, scope);

    let mut reading = Reading::new();
    for page in crate::reader::pages(document) {
        if page.number < scope.start || page.number > scope.end {
            continue;
        }
        for sentence in crate::reader::sentences(&page.text) {
            read_sentence(
                &sentence,
                page.number,
                &verbs,
                wordnet,
                roster,
                &mut reading,
            );
        }
    }

    if std::env::var("RHEO_DEBUG_CONSISTENCY").is_ok() {
        for fact in &reading.facts {
            eprintln!(
                "FACT subject={:?} state={:?} polarity={} quantifier={:?} class={:?}",
                fact.subject, fact.state, fact.polarity, fact.quantifier, fact.class_scope
            );
        }
    }
    if reading.claims.is_empty() {
        return Ok(Reply::unknown(
            question,
            "no formalizable claims to compare; a document with no claims is not called logical",
        )
        .at(scope.clone()));
    }
    let groups = crate::exclusive::discover(document);
    let functional = crate::functions::discover(document);
    let (pairs, temporal, contrasts) = analyze(
        &reading.facts,
        &reading.events,
        &reading.relations,
        wordnet,
        &groups,
        &functional,
    );
    let pair_count = pairs.len();
    let temporal_count = temporal.len();
    let contrast_count = contrasts.len();
    let numeric = numeric_conflicts(document, &scope);
    let numeric_count = numeric.len();
    let hard = pair_count + temporal_count + numeric_count;
    let mut reply = Reply::new(
        question,
        Verdict::Consistency {
            checked: reading.claims.len(),
            kind,
            pairs,
            temporal,
            contrasts,
            numeric,
        },
    );
    if hard == 0 {
        reply.notes.push(
            "no explicit positive/negative pair or temporal conflict; state changes and multiple senses are not contradictions"
                .to_string(),
        );
        reply.notes.push(
            "timeline checks order only claims with explicit years and a declared state profile"
                .to_string(),
        );
        reply.notes.push(
            "this is a check of the attested claims, not a proof of global consistency".to_string(),
        );
    } else {
        reply.notes.push(format!(
            "{pair_count} explicit pair(s), {temporal_count} temporal conflict(s), {numeric_count} numeric conflict(s)"
        ));
        reply.notes.push(
            "temporal conflicts are inferred under the declared state profile, not observed"
                .to_string(),
        );
    }
    if contrast_count > 0 {
        reply.notes.push(format!(
            "{contrast_count} narrative contrast(s), not counted as inconsistencies"
        ));
    }
    Ok(reply.at(scope.clone()))
}

fn numeric_conflicts(document: &str, scope: &Scope) -> Vec<NumericConflict> {
    let text = scoped_text(document, scope);
    let audit = plugin_lp::prose::audit(&text);
    let mut out = Vec::new();
    for finding in audit.findings {
        match finding {
            plugin_lp::prose::Finding::DimensionError {
                section,
                sentence,
                left_unit,
                left_dimension,
                right_unit,
                right_dimension,
            } => out.push(NumericConflict {
                kind: "dimension_error".to_string(),
                section,
                sentence,
                detail: format!(
                    "cannot add {left_unit} ({left_dimension:?}) and {right_unit} ({right_dimension:?})"
                ),
            }),
            plugin_lp::prose::Finding::Overrun(overrun) => out.push(NumericConflict {
                kind: "overrun".to_string(),
                section: overrun.unit.clone(),
                sentence: String::new(),
                detail: format!(
                    "total {} exceeds limit {}",
                    overrun.total_text(),
                    overrun.limit_text()
                ),
            }),
            plugin_lp::prose::Finding::Unattributed { unit, bounds } => out.push(NumericConflict {
                kind: "unattributed_bound".to_string(),
                section: unit,
                sentence: String::new(),
                detail: format!("{} competing bounds", bounds.len()),
            }),
        }
    }
    out
}

fn scoped_text(document: &str, scope: &Scope) -> String {
    let mut out = String::new();
    for page in crate::reader::pages(document) {
        if page.number < scope.start || page.number > scope.end {
            continue;
        }
        if !out.is_empty() {
            out.push('\u{c}');
        }
        out.push_str(&format!("=== page {} ===\n{}\n", page.number, page.text));
    }
    out
}

fn verb_set(wordnet: &WordNet) -> BTreeSet<String> {
    let mut verbs = wordnet.verb_forms().clone();
    for lemma in wordnet.verb_lemmas() {
        for form in crate::cues::forms(lemma) {
            verbs.insert(form);
        }
    }
    verbs
}

/// "Whole document" means every page of the text, not the last page that
/// happened to admit a graph event. A copula-only page still carries a claim.
fn document_scope(document: &str, scope: &Scope) -> Scope {
    match crate::reader::pages(document).last() {
        Some(last) if scope.label == "whole document" => Scope {
            start: 1,
            end: last.number,
            label: scope.label.clone(),
        },
        _ => scope.clone(),
    }
}

fn is_unresolved_pronoun(subject: &str) -> bool {
    matches!(
        subject,
        "it" | "this"
            | "that"
            | "there"
            | "they"
            | "these"
            | "those"
            | "we"
            | "you"
            | "i"
            | "here"
            | "he"
            | "she"
            | "someone"
            | "something"
            | "anyone"
            | "anything"
    )
}

fn read_sentence(
    sentence: &str,
    page: usize,
    verbs: &BTreeSet<String>,
    wordnet: &WordNet,
    roster: Option<&Roster>,
    reading: &mut Reading,
) {
    // A conditional clause is not an assertion: `the end tag is optional if
    // the body is not followed by a comment` cannot contradict `the end tag is
    // not optional`. Refuse to read any fact or event from it rather than
    // strip the condition.
    if conditional_marker(sentence) || qualified_marker(sentence) {
        return;
    }

    // A contrast sentence often has an adjunct before the main clause
    // (`But then, without explanation, Betty marries Bob`); the final comma
    // clause is the claim, so its subject is attested.
    let clause = if contrast_marker(sentence) {
        final_clause(sentence).unwrap_or(sentence)
    } else {
        sentence
    };
    let tokens = crate::reader::tokenize(clause);
    let year = extract_year(sentence);

    // A copular adjective is a state: `X is [not] A`.
    if let Some((subject, object, negative)) = copula_claim(sentence) {
        let subject = match roster {
            Some(roster) => roster
                .canonical(&subject)
                .unwrap_or_else(|| normalize(&subject)),
            None => normalize(&subject),
        };
        let subject = core_subject(&subject);
        let object = strip_determiner(&object);
        // A subjective copula is not truth-apt; the sentence ends here.
        if object
            .split_whitespace()
            .next()
            .is_some_and(subjective_state)
        {
            return;
        }
        let (state_word, class_scope) = complement(object);
        if !subject.is_empty() && !is_unresolved_pronoun(&subject) && !state_word.is_empty() {
            let state = wordnet.states().canonical(&state_word);
            let scope = scope_of(sentence);
            let measurement = parse_measurement(object);
            let quantifier = quantifier_of(&subject);
            for subject in distribute_subject(&subject) {
                reading.claims.insert((
                    subject.clone(),
                    state.clone(),
                    year.map(|year| year.to_string()).unwrap_or_default(),
                ));
                reading.facts.push(Fact {
                    subject,
                    state: state.clone(),
                    polarity: !negative,
                    year,
                    scope: scope.clone(),
                    measurement: measurement.clone(),
                    quantifier: quantifier.clone(),
                    class_scope: class_scope.clone(),
                    page,
                    sentence: sentence.to_string(),
                });
            }
        }
    }

    // An attributive state: `the pure field` attributes `pure` to `field`, but
    // only when `pure` is a declared state. Every other adjective is a compound
    // noun, a colour, or a quantity, not a claim, so it is ignored.
    for (index, token) in tokens.iter().enumerate() {
        if !wordnet.states().declares(token) {
            continue;
        }
        if subjective_state(token) {
            continue;
        }
        let Some(head) = tokens.get(index + 1) else {
            continue;
        };
        if crate::reader::stopword(head) || wordnet.states().declares(head) {
            continue;
        }
        let subject = match roster {
            Some(roster) => roster.canonical(head).unwrap_or_else(|| normalize(head)),
            None => normalize(head),
        };
        if subject.is_empty() {
            continue;
        }
        let state = wordnet.states().canonical(token);
        reading.claims.insert((
            subject.clone(),
            state.clone(),
            year.map(|year| year.to_string()).unwrap_or_default(),
        ));
        reading.facts.push(Fact {
            subject,
            state,
            polarity: true,
            year,
            scope: scope_of(sentence),
            measurement: None,
            quantifier: None,
            class_scope: None,
            page,
            sentence: sentence.to_string(),
        });
    }

    // An expletive or pronoun copula (`it is necessary to wait`, `there is a
    // table`) has no lexical subject; the adjective or noun after the copula
    // is a predicate, not the subject of the later verb.
    if let Some((subject, _, _)) = copula_claim(sentence)
        && is_unresolved_pronoun(&normalize(&core_subject(&subject)))
    {
        return;
    }

    // The main verb. A relation whose verb has no declared state is still an
    // attested claim, just not one the algebra can contradict.
    let Some((index, verb)) = main_verb(&tokens, verbs, wordnet) else {
        return;
    };
    if std::env::var("RHEO_DEBUG_CONSISTENCY").is_ok() {
        eprintln!("SENT {sentence:?}\nTOKENS {tokens:?}\nVERB index={index} {verb:?}");
    }
    let subject = core_subject(&normalize(&subject_phrase(&tokens[..index])));
    if subject.is_empty() || is_unresolved_pronoun(&subject) {
        return;
    }
    let object = object_head(&tokens[index + 1..]);
    let projection = state::project(verb, &object, wordnet);
    let predicate = projection
        .as_ref()
        .map(|projection| projection.state.clone())
        .unwrap_or_else(|| wordnet.inflected_lemma(verb));
    reading.claims.insert((
        subject.clone(),
        predicate,
        year.map(|year| year.to_string())
            .unwrap_or_else(|| normalize(&object)),
    ));
    let polarity = affirmed(&tokens, index);

    // A subject-verb-object claim: `X causes Y` and `X does not cause Y`
    // contradict when the verb has no state projection and the object head is
    // the same. The relational fact is keyed by `verb object`.
    // A prepositional adjunct (`married in 1995`, `worked at the mine`) is not
    // an object: the verb is intransitive there.
    let adjunct = tokens.get(index + 1).is_some_and(|next| {
        matches!(
            next.as_str(),
            "in" | "at" | "on" | "by" | "from" | "with" | "for" | "of"
        )
    });
    let lemma = wordnet.inflected_lemma(verb);
    let mut state_verb = lemma.clone();
    let mut state_object = normalize(&object);
    let mut alternation: Option<(String, String, bool)> = None;
    match lemma.as_str() {
        "belong" | "count" | "classify" => {
            let class = normalize(&object_head(&tokens[index + 1..]));
            alternation = Some((subject.clone(), class, polarity));
        }
        "take" if object.contains("air") => {
            state_verb = "fly".to_string();
            state_object = String::new();
        }
        "circle" | "orbit" => {
            state_verb = "revolve".to_string();
        }
        "come" | "originate" if tokens.get(index + 1).is_some_and(|next| next == "from") => {
            let agent = normalize(&object);
            let patient = object_head(&tokens[..index]);
            alternation = Some((agent, format!("cause {patient}"), polarity));
        }
        _ => {}
    }
    let transitive_object = !object.is_empty()
        && !adjunct
        && !tokens.iter().any(|token| token == "by")
        && projection
            .as_ref()
            .is_none_or(|projection| projection.role == state::Role::Object);
    if transitive_object {
        let state = if state_object.is_empty() {
            state_verb.clone()
        } else {
            format!("{state_verb} {state_object}")
        };
        let quantifier = quantifier_of(&subject);
        for subject in distribute_subject(&subject) {
            reading.claims.insert((
                subject.clone(),
                state.clone(),
                year.map(|year| year.to_string()).unwrap_or_default(),
            ));
            reading.facts.push(Fact {
                subject,
                state: state.clone(),
                polarity,
                year,
                scope: scope_of(sentence),
                measurement: None,
                quantifier: quantifier.clone(),
                class_scope: None,
                page,
                sentence: sentence.to_string(),
            });
        }
    } else if object.is_empty() && !adjunct && !subject.split_whitespace().any(|word| word == "to")
    {
        // An intransitive verb is its own state: `penguins cannot fly`. A
        // predicate fragment (`necessary to`) is not a subject.
        for subject in distribute_subject(&subject) {
            reading.facts.push(Fact {
                subject,
                state: state_verb.clone(),
                polarity,
                year,
                scope: scope_of(sentence),
                measurement: None,
                quantifier: None,
                class_scope: None,
                page,
                sentence: sentence.to_string(),
            });
        }
    }
    if let Some((subject, state, polarity)) = alternation {
        for subject in distribute_subject(&subject) {
            reading.facts.push(Fact {
                subject,
                state: state.clone(),
                polarity,
                year,
                scope: scope_of(sentence),
                measurement: None,
                quantifier: None,
                class_scope: None,
                page,
                sentence: sentence.to_string(),
            });
        }
    }

    if polarity {
        reading.relations.push(Relation {
            subject: subject.clone(),
            verb: wordnet.inflected_lemma(verb),
            object: normalize(&object),
            page,
            sentence: sentence.to_string(),
        });
    }

    // Project the result onto the subject only when it is the undergoer: an
    // intransitive or passive verb, or a self-directed projection. A transitive
    // active verb's result belongs to its object, which this slice abstains on
    // rather than fabricate onto the agent.
    let Some(projection) = projection else {
        return;
    };
    let apply_to_subject = projection.role == state::Role::Subject
        || !transitive_after(&tokens, index)
        || tokens.iter().any(|token| token == "by");
    if !apply_to_subject {
        return;
    }
    if polarity {
        reading.facts.push(Fact {
            subject: subject.clone(),
            state: projection.state.clone(),
            polarity: true,
            year,
            scope: scope_of(sentence),
            measurement: None,
            quantifier: None,
            class_scope: None,
            page,
            sentence: sentence.to_string(),
        });
        reading.events.push(Event {
            subject,
            result: projection.state,
            verb: verb.to_string(),
            year,
            page,
            sentence: sentence.to_string(),
        });
    } else {
        reading.facts.push(Fact {
            subject,
            state: projection.state,
            polarity: false,
            year,
            scope: scope_of(sentence),
            measurement: None,
            quantifier: None,
            class_scope: None,
            page,
            sentence: sentence.to_string(),
        });
    }
}

/// The main verb: the first verb-form token that is neither a copula nor an
/// auxiliary (modals and `do`-support), and not a copular participle. Taking
/// the first keeps nouns that are also verb lemmas (`coal`, `mine`) out of the
/// claim set.
fn main_verb<'a>(
    tokens: &'a [String],
    verbs: &BTreeSet<String>,
    wordnet: &WordNet,
) -> Option<(usize, &'a String)> {
    let passive = tokens.iter().any(|token| token == "by");
    for (index, token) in tokens.iter().enumerate() {
        let lemma = wordnet.inflected_lemma(token);
        let known =
            verbs.contains(token) || (lemma != *token && wordnet.verb_lemmas().contains(&lemma));
        if !known || auxiliary(token) {
            continue;
        }
        // The subject precedes the verb; a verb-form token with no subject is a
        // proper noun that is also a verb lemma (`Bob`).
        if subject_phrase(&tokens[..index]).is_empty() {
            continue;
        }
        // A participle after a copula is a state (`was married`), read by the
        // copula path, unless a `by` makes it a passive (`was killed by`).
        if is_copula(&tokens[index - 1]) && !passive {
            continue;
        }
        // `cracking one's knuckles causes …`: `knuckles` is a noun in the
        // subject followed by the finite verb. `prevents fractures` keeps
        // `prevents` because it is not a noun.
        if wordnet.is_noun(token) {
            let next = tokens.get(index + 1);
            let finite = next.is_some_and(|next| {
                verbs.contains(next)
                    && (auxiliary(next)
                        || wordnet.inflected_lemma(next) != *next
                        || (next.ends_with('s') && !next.ends_with("ss")))
            });
            let preposition = next.is_some_and(|next| {
                matches!(
                    next.as_str(),
                    "of" | "from" | "in" | "for" | "with" | "on" | "at" | "to" | "by" | "as"
                )
            }) && tokens[index + 2..]
                .iter()
                .any(|later| verbs.contains(later));
            if finite || preposition {
                continue;
            }
        }
        // `swallowed chewing gum takes …`: a gerund/participle followed by a
        // content head and then a verb modifies the subject; the verb is the
        // later one.
        let participle = token.ends_with("ing") || token.ends_with("ed");
        if participle
            && let Some(head) = tokens.get(index + 1)
            && !crate::reader::stopword(head)
            && !crate::closure::is_determiner(head)
            && tokens
                .get(index + 2)
                .is_some_and(|next| verbs.contains(next))
        {
            continue;
        }
        return Some((index, token));
    }
    None
}

fn auxiliary(token: &str) -> bool {
    is_copula(token)
        || matches!(
            token,
            "do" | "does"
                | "did"
                | "can"
                | "will"
                | "would"
                | "could"
                | "should"
                | "may"
                | "might"
                | "must"
                | "shall"
        )
}

fn transitive_after(tokens: &[String], index: usize) -> bool {
    tokens.get(index + 1).is_some_and(|token| {
        !crate::reader::stopword(token) && !crate::closure::is_determiner(token)
    })
}

/// A claim is affirmative unless a negation precedes its verb (`never had`,
/// `did not open`). A negation after the verb does not govern it.
fn affirmed(tokens: &[String], verb_index: usize) -> bool {
    tokens
        .iter()
        .position(|token| is_negator(token))
        .is_none_or(|position| position > verb_index)
}

fn analyze(
    facts: &[Fact],
    events: &[Event],
    relations: &[Relation],
    wordnet: &WordNet,
    groups: &[crate::exclusive::ExclusiveGroup],
    functional: &std::collections::BTreeSet<String>,
) -> (Vec<Inconsistency>, Vec<TemporalConflict>, Vec<Contrast>) {
    let pairs = polarity_pairs(facts, wordnet, groups, functional);
    let temporal = requirement_conflicts(facts, events, wordnet);
    let contrasts = narrative_contrasts(relations);
    (pairs, temporal, contrasts)
}

/// Distribute a plural copular subject: `video or audio elements` asserts of
/// `video elements` and `audio elements` when the right conjunct carries a
/// head noun. A single-word right side (`cats and dogs`) is left whole, and a
/// multi-word left side is not guessed.
/// An appositive or exemplar clause is not part of the subject head:
/// `pacus, South American fish …` -> `pacus`; `fossil fuels such as …` ->
/// `fossil fuels`.
fn core_subject(subject: &str) -> String {
    let lower = subject.to_ascii_lowercase();
    for marker in [" such as ", " including ", " related to "] {
        if let Some(at) = lower.find(marker) {
            return subject[..at].trim().to_string();
        }
    }
    if let Some(at) = subject.find(',') {
        return subject[..at].trim().to_string();
    }
    subject.to_string()
}

fn distribute_subject(subject: &str) -> Vec<String> {
    let split = subject
        .split_once(" or ")
        .or_else(|| subject.split_once(" and "));
    let Some((left, right)) = split else {
        return vec![subject.to_string()];
    };
    let left_words: Vec<&str> = left.split_whitespace().collect();
    let right_words: Vec<&str> = right.split_whitespace().collect();
    if left_words.len() == 1 && right_words.len() >= 2 {
        let head = right_words.last().expect("right side is non-empty");
        return vec![format!("{} {}", left_words[0], head), right.to_string()];
    }
    vec![subject.to_string()]
}

/// A claim qualified by conditions is not the unqualified claim. `visible ...
/// but only under very favorable conditions` does not contradict `not visible
/// to the naked eye`; the qualifier may be exactly why both hold. Refuse the
/// fact rather than drop the qualifier.
fn qualified_marker(sentence: &str) -> bool {
    let lower = sentence.to_ascii_lowercase();
    [
        "but only",
        "only under",
        "under very favorable",
        "under favorable",
        "under certain",
        "under the right conditions",
        "if one knows exactly",
        "in moderation",
        "in small amounts",
        "at low doses",
        "for most people",
        "for adults",
        "for children",
        "in general",
        "in safe code",
        "in nature",
        "by itself",
        "always",
        "consistently",
        "predominantly",
        "necessarily",
        "significantly",
        "fully",
        "usually",
        "often",
        "sometimes",
        "mostly",
        "largely",
        "generally",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
        || dose_marker(&lower)
}

/// `in large doses`, `at high amounts`: a quantity qualifier is not the
/// unqualified claim.
fn dose_marker(lower: &str) -> bool {
    let tokens: Vec<&str> = lower
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    tokens.iter().enumerate().any(|(index, token)| {
        matches!(
            *token,
            "dose" | "doses" | "amount" | "amounts" | "quantity" | "quantities"
        ) && tokens[..index]
            .iter()
            .rev()
            .take(3)
            .any(|before| matches!(*before, "in" | "at"))
    })
}

/// Whether the sentence is governed by a condition. A conditional statement
/// is evidence of a rule, not of the state it names, so it never contributes a
/// fact. The markers are declared here, not inferred from punctuation.
fn conditional_marker(sentence: &str) -> bool {
    let lower = sentence.to_ascii_lowercase();
    if lower.starts_with("if ") || lower.starts_with("unless ") || lower.starts_with("when ") {
        return true;
    }
    [
        " if ",
        " unless ",
        " when ",
        " whenever ",
        " provided ",
        " only if ",
        " in case ",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

/// `330 metres tall` -> (330, metre, tall). The value must be numeric and the
/// next word a unit; otherwise the object is an ordinary state, not a
/// measurement.
fn parse_measurement(object: &str) -> Option<Measurement> {
    let mut words = object.split_whitespace();
    let raw = words.next()?;
    let value = raw
        .trim_matches(|ch: char| !(ch.is_ascii_digit() || ch == '.' || ch == ','))
        .replace(',', "");
    if value.is_empty() || !value.chars().any(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let value = rheo_math::exact::parse(&value).ok()?;
    let unit = words.next()?.to_lowercase();
    if !unit.chars().all(char::is_alphabetic) {
        return None;
    }
    let unit = unit.trim_end_matches('s').to_string();
    let property = words.next().unwrap_or("").to_lowercase();
    Some(Measurement {
        value,
        unit,
        property,
    })
}

/// The version/edition qualifier after a state: `valid in HTML 4.01` is
/// scoped to `html 4.01`. An unscoped claim and a version-scoped one are not
/// compared, because the version may be exactly why both hold. A locative
/// adjunct (`in low-earth orbit`, `from space`) is part of the claim, not a
/// version scope, so it does not split the pair.
fn scope_of(sentence: &str) -> Option<String> {
    let lower = sentence.to_ascii_lowercase();
    for marker in [" according to ", " in ", " under ", " within "] {
        let Some(index) = lower.rfind(marker) else {
            continue;
        };
        let tail = sentence[index + marker.len()..]
            .trim()
            .trim_end_matches(['.', ';', ',', '!', '?'])
            .trim();
        let version = tail.to_ascii_lowercase();
        let versionish = version.starts_with("html")
            || version.starts_with("xhtml")
            || version.starts_with("version ")
            || version.starts_with("edition ")
            || version.starts_with("v")
                && version.chars().nth(1).is_some_and(|ch| ch.is_ascii_digit())
            || version.chars().next().is_some_and(|ch| ch.is_ascii_digit());
        if versionish && !tail.is_empty() && tail.chars().count() <= 40 {
            return Some(version);
        }
    }
    None
}

fn same_option(left: &Option<String>, right: &Option<String>) -> bool {
    left == right
}

/// `the`, `a`, `an`, `this` … are not the state a copula attributes.
fn strip_determiner(object: &str) -> &str {
    let object = object.trim();
    for prefix in ["the ", "a ", "an ", "this ", "that ", "these ", "those "] {
        if let Some(rest) = object.strip_prefix(prefix) {
            return rest.trim();
        }
    }
    object
}

/// Evaluative adjectives are not truth-apt; a claim using one refuses.
fn subjective_state(word: &str) -> bool {
    matches!(
        word,
        "best"
            | "worst"
            | "nice"
            | "beautiful"
            | "ugly"
            | "delicious"
            | "tasty"
            | "boring"
            | "interesting"
            | "fun"
            | "awesome"
            | "terrible"
            | "amazing"
            | "lovely"
            | "pleasant"
    )
}

fn is_quantifier(word: &str) -> bool {
    matches!(
        word,
        "some" | "most" | "many" | "few" | "several" | "all" | "every" | "any" | "each" | "both"
    )
}

fn quantifier_of(subject: &str) -> Option<String> {
    let first = subject.split_whitespace().next()?;
    is_quantifier(first).then(|| first.to_string())
}

/// The comparison class of a superlative: `largest hot desert` compares hot
/// deserts, `largest desert` compares all deserts. Different classes are not
/// one proposition.
/// The complement head and its comparison class. `bad for you` -> `bad`;
/// `a slow-moving liquid` -> `liquid`; `the largest hot desert` -> `desert`
/// with class `largest hot`, so a different subclass refuses the pair.
fn complement(object: &str) -> (String, Option<String>) {
    const SUPERLATIVE: &[&str] = &[
        "largest", "smallest", "tallest", "highest", "longest", "shortest", "oldest", "youngest",
        "fastest", "slowest", "biggest", "greatest", "deepest", "widest", "heaviest", "least",
        "most", "warmest", "hottest", "coldest", "nearest", "closest",
    ];
    let words: Vec<&str> = object.split_whitespace().collect();
    if words.is_empty() {
        return (String::new(), None);
    }
    let preposition = words.iter().position(|word| {
        matches!(
            *word,
            "for" | "from" | "of" | "in" | "to" | "with" | "on" | "at" | "by" | "than"
        )
    });
    let (index, modifiers) = match preposition {
        Some(0) => (0, 0),
        Some(at) => (at - 1, at - 1),
        None => (words.len() - 1, words.len() - 1),
    };
    let superlative = words[..modifiers]
        .iter()
        .any(|word| SUPERLATIVE.contains(word));
    let class = superlative.then(|| {
        words
            .iter()
            .enumerate()
            .filter(|(position, _)| *position != index)
            .map(|(_, word)| *word)
            .collect::<Vec<&str>>()
            .join(" ")
    });
    (
        words[index].to_string(),
        class.filter(|class| !class.is_empty()),
    )
}

fn same_scope(left: Option<&str>, right: Option<&str>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

/// A demonstrative subject (`this attribute`, `that element`) is bound to its
/// page: two occurrences may name different referents.
fn deictic_subject(subject: &str) -> bool {
    matches!(
        subject.split_whitespace().next(),
        Some("this" | "that" | "these" | "those")
    )
}

/// State identity up to a verb or object synonym: `drain concrete` and
/// `discharge concrete` are one claim; `fly` and `fly` agree.
fn states_agree(wordnet: &WordNet, left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let (left_verb, left_object) = left.split_once(' ').unwrap_or((left, ""));
    let (right_verb, right_object) = right.split_once(' ').unwrap_or((right, ""));
    let verb = left_verb == right_verb
        || wordnet.synonyms(left_verb).contains(right_verb)
        || wordnet.synonyms(right_verb).contains(left_verb);
    let object = left_object == right_object
        || left_object.is_empty()
        || right_object.is_empty()
        || wordnet.synonyms(left_object).contains(right_object)
        || wordnet.synonyms(right_object).contains(left_object);
    verb && object
}

/// Two facts conflict when they attribute incompatible states over the same
/// interval: an explicit negation, or two complementary antonymous states.
/// A fact with a year is valid at that year; a fact without one is valid
/// throughout. Disjoint years are a state change, not a contradiction. Duplicate
/// readings of one sentence (copula and projection) collapse to one pair.
fn polarity_pairs(
    facts: &[Fact],
    wordnet: &WordNet,
    groups: &[crate::exclusive::ExclusiveGroup],
    functional: &std::collections::BTreeSet<String>,
) -> Vec<Inconsistency> {
    let overlap =
        |left: Option<u32>, right: Option<u32>| left.is_none() || right.is_none() || left == right;
    let mut by_subject: BTreeMap<&str, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
    for (index, fact) in facts.iter().enumerate() {
        let entry = by_subject.entry(fact.subject.as_str()).or_default();
        if fact.polarity {
            entry.0.push(index);
        } else {
            entry.1.push(index);
        }
    }
    let mut pairs = Vec::new();
    for (positives, negatives) in by_subject.values() {
        let found = positives.iter().find_map(|&left| {
            negatives.iter().find_map(|&right| {
                let (affirmed, denied) = (&facts[left], &facts[right]);
                (overlap(affirmed.year, denied.year)
                    && same_scope(affirmed.scope.as_deref(), denied.scope.as_deref())
                    && same_option(&affirmed.quantifier, &denied.quantifier)
                    && same_option(&affirmed.class_scope, &denied.class_scope)
                    && states_agree(wordnet, &affirmed.state, &denied.state)
                    && (!deictic_subject(&affirmed.subject) && !deictic_subject(&denied.subject)
                        || affirmed.page == denied.page))
                    .then_some((left, right))
            })
        });
        let Some((left, right)) = found else { continue };
        let (affirmed, denied) = (&facts[left], &facts[right]);
        pairs.push(Inconsistency {
            positive: evidence(affirmed.page, &affirmed.sentence),
            negative: evidence(denied.page, &denied.sentence),
        });
    }
    // Two affirmative states of one subject that are complementary antonyms
    // conflict over the same interval; contrary antonyms do not.
    let mut emitted: BTreeSet<(&str, &str, &str)> = BTreeSet::new();
    for left in 0..facts.len() {
        for right in left + 1..facts.len() {
            let (affirmed, denied) = (&facts[left], &facts[right]);
            if !affirmed.polarity
                || !denied.polarity
                || affirmed.subject != denied.subject
                || !(wordnet
                    .states()
                    .complementary(&affirmed.state, &denied.state)
                    || wordnet.states().same_group(&affirmed.state, &denied.state)
                    || groups
                        .iter()
                        .any(|group| group.contains(&affirmed.state, &denied.state)))
                || !overlap(affirmed.year, denied.year)
                || !same_scope(affirmed.scope.as_deref(), denied.scope.as_deref())
                || !same_option(&affirmed.quantifier, &denied.quantifier)
                || !same_option(&affirmed.class_scope, &denied.class_scope)
            {
                continue;
            }
            let key = if affirmed.state <= denied.state {
                (
                    affirmed.subject.as_str(),
                    affirmed.state.as_str(),
                    denied.state.as_str(),
                )
            } else {
                (
                    affirmed.subject.as_str(),
                    denied.state.as_str(),
                    affirmed.state.as_str(),
                )
            };
            if emitted.insert(key) {
                pairs.push(Inconsistency {
                    positive: evidence(affirmed.page, &affirmed.sentence),
                    negative: evidence(denied.page, &denied.sentence),
                });
            }
        }
    }
    // A definite functional relation has one value: `the capital of
    // Australia` cannot be both Sydney and Canberra. Complementary/group
    // states were already emitted above; measurements have their own law.
    let mut relations: BTreeSet<(String, String, String)> = BTreeSet::new();
    for left in 0..facts.len() {
        for right in left + 1..facts.len() {
            let (first, second) = (&facts[left], &facts[right]);
            if !first.polarity
                || !second.polarity
                || first.subject != second.subject
                || first.state == second.state
                || !functions::functional_subject(&first.subject, functional)
                || !overlap(first.year, second.year)
                || (first.measurement.is_some() && second.measurement.is_some())
            {
                continue;
            }
            let already = wordnet.states().complementary(&first.state, &second.state)
                || wordnet.states().same_group(&first.state, &second.state)
                || groups
                    .iter()
                    .any(|group| group.contains(&first.state, &second.state));
            if already {
                continue;
            }
            let key = if first.state <= second.state {
                (
                    first.subject.clone(),
                    first.state.clone(),
                    second.state.clone(),
                )
            } else {
                (
                    first.subject.clone(),
                    second.state.clone(),
                    first.state.clone(),
                )
            };
            if relations.insert(key) {
                pairs.push(Inconsistency {
                    positive: evidence(first.page, &first.sentence),
                    negative: evidence(second.page, &second.sentence),
                });
            }
        }
    }

    // Two positive measurements of one subject, in the same unit and of the
    // same property, cannot hold different values.
    let mut measured: BTreeSet<(String, String, String, String, String)> = BTreeSet::new();
    for left in 0..facts.len() {
        for right in left + 1..facts.len() {
            let (first, second) = (&facts[left], &facts[right]);
            if !first.polarity || !second.polarity || first.subject != second.subject {
                continue;
            }
            let (Some(a), Some(b)) = (&first.measurement, &second.measurement) else {
                continue;
            };
            if a.unit != b.unit || a.property != b.property || a.value == b.value {
                continue;
            }
            let (low, high) = if a.value <= b.value {
                (&a.value, &b.value)
            } else {
                (&b.value, &a.value)
            };
            let pair = (
                first.subject.clone(),
                a.unit.clone(),
                a.property.clone(),
                rheo_math::exact::format_exact(low),
                rheo_math::exact::format_exact(high),
            );
            if measured.insert(pair) {
                pairs.push(Inconsistency {
                    positive: evidence(first.page, &first.sentence),
                    negative: evidence(second.page, &second.sentence),
                });
            }
        }
    }
    pairs
}

struct Ending {
    year: u32,
    terminal: bool,
    page: usize,
    sentence: String,
}

/// An event ends its pre-state and every assertion presupposes existence. A
/// later assertion that requires a state ended earlier, with no restart, is a
/// temporal conflict.
fn requirement_conflicts(
    facts: &[Fact],
    events: &[Event],
    wordnet: &WordNet,
) -> Vec<TemporalConflict> {
    let mut ended: BTreeMap<(String, String), Vec<Ending>> = BTreeMap::new();
    let mut started: BTreeMap<(String, String), Vec<u32>> = BTreeMap::new();
    for event in events {
        if let Some(year) = event.year {
            started
                .entry((event.subject.clone(), event.result.clone()))
                .or_default()
                .push(year);
            if let Some(pre) = state::pre_state(&event.result, wordnet) {
                ended
                    .entry((event.subject.clone(), pre))
                    .or_default()
                    .push(Ending {
                        year,
                        terminal: state::is_terminal(&event.result),
                        page: event.page,
                        sentence: event.sentence.clone(),
                    });
            }
        }
    }

    let mut requirements: Vec<Requirement> = Vec::new();
    for fact in facts {
        if fact.polarity
            && let Some(year) = fact.year
        {
            requirements.push(Requirement {
                subject: fact.subject.clone(),
                state: state::EXISTENCE.to_string(),
                label: fact.state.clone(),
                year,
                page: fact.page,
                sentence: fact.sentence.clone(),
            });
        }
    }
    for event in events {
        if let Some(year) = event.year {
            let mut states = vec![state::EXISTENCE.to_string()];
            if let Some(pre) = state::pre_state(&event.result, wordnet)
                && !states.contains(&pre)
            {
                states.push(pre);
            }
            for required in states {
                requirements.push(Requirement {
                    subject: event.subject.clone(),
                    state: required,
                    label: event.verb.clone(),
                    year,
                    page: event.page,
                    sentence: event.sentence.clone(),
                });
            }
        }
    }

    let mut temporal = Vec::new();
    let mut seen: BTreeSet<(String, String, u32, u32, usize, usize)> = BTreeSet::new();
    for requirement in &requirements {
        let Some(endings) = ended.get(&(requirement.subject.clone(), requirement.state.clone()))
        else {
            continue;
        };
        for ending in endings {
            if ending.year >= requirement.year {
                continue;
            }
            let restarted = !ending.terminal
                && started
                    .get(&(requirement.subject.clone(), requirement.state.clone()))
                    .is_some_and(|years| {
                        years
                            .iter()
                            .any(|start| *start > ending.year && *start < requirement.year)
                    });
            if restarted {
                continue;
            }
            let key = (
                requirement.subject.clone(),
                requirement.state.clone(),
                ending.year,
                requirement.year,
                ending.page,
                requirement.page,
            );
            if !seen.insert(key) {
                continue;
            }
            temporal.push(TemporalConflict {
                subject: requirement.subject.clone(),
                event: requirement.label.clone(),
                state: requirement.state.clone(),
                basis: "declared state profile".to_string(),
                earlier_year: ending.year,
                later_year: requirement.year,
                earlier: evidence(ending.page, &ending.sentence),
                later: evidence(requirement.page, &requirement.sentence),
            });
        }
    }
    temporal
}

/// A same-subject change with a contrast marker is a note, never a hard count.
fn narrative_contrasts(relations: &[Relation]) -> Vec<Contrast> {
    let mut by_subject: BTreeMap<String, Vec<&Relation>> = BTreeMap::new();
    for relation in relations {
        by_subject
            .entry(relation.subject.clone())
            .or_default()
            .push(relation);
    }
    let mut contrasts = Vec::new();
    let mut seen: BTreeSet<(String, usize, String, usize, String)> = BTreeSet::new();
    for (subject, rows) in &by_subject {
        for first in rows {
            for second in rows {
                if first.page >= second.page
                    || (first.verb == second.verb && first.object == second.object)
                    || !contrast_marker(&second.sentence)
                {
                    continue;
                }
                let key = (
                    subject.clone(),
                    first.page,
                    first.sentence.clone(),
                    second.page,
                    second.sentence.clone(),
                );
                if seen.insert(key) {
                    contrasts.push(Contrast {
                        subject: subject.clone(),
                        first: evidence(first.page, &first.sentence),
                        second: evidence(second.page, &second.sentence),
                    });
                }
            }
        }
    }
    contrasts
}

fn evidence(page: usize, sentence: &str) -> Evidence {
    let proof = rheo_reason::reader_cert::source_proof(page, sentence);
    Evidence {
        support: rheo_reason::support::Support::provenance(),
        page,
        quote: sentence.to_string(),
        id: Some(proof.clone()),
        proof: Some(proof),
    }
}

fn normalize(text: &str) -> String {
    let mut text = text.trim().to_ascii_lowercase();
    for article in ["the ", "a ", "an "] {
        if let Some(rest) = text.strip_prefix(article) {
            text = rest.to_string();
            break;
        }
    }
    crate::index::normalize(&text)
}

fn copula_claim(sentence: &str) -> Option<(String, String, bool)> {
    let tokens = crate::reader::tokenize(sentence);
    let copula = tokens
        .iter()
        .position(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))?;
    let next = tokens.get(copula + 1)?;
    let negative = matches!(next.as_str(), "not" | "never");
    let object_start = if negative { copula + 2 } else { copula + 1 };
    let subject = canonical_subject(&tokens[..copula]).join(" ");
    let object = tokens.get(object_start..)?.join(" ");
    if subject.trim().is_empty() || object.trim().is_empty() {
        return None;
    }
    Some((subject, object, negative))
}

fn extract_year(text: &str) -> Option<u32> {
    crate::reader::tokenize(text).into_iter().find_map(|token| {
        let digits: String = token.chars().filter(char::is_ascii_digit).collect();
        let year: u32 = digits.parse().ok()?;
        (1900..=2099).contains(&year).then_some(year)
    })
}

fn final_clause(sentence: &str) -> Option<&str> {
    let (_, tail) = sentence.rsplit_once(',')?;
    let clause = tail.trim().trim_end_matches('.');
    (!clause.is_empty()).then_some(clause)
}

fn contrast_marker(sentence: &str) -> bool {
    let lower = sentence.to_ascii_lowercase();
    [
        "but ",
        "however",
        "nevertheless",
        "yet ",
        "instead",
        "although",
        "though",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn is_negator(token: &str) -> bool {
    matches!(token, "not" | "never" | "no" | "none" | "cannot") || token.contains("n't")
}

fn is_copula(token: &str) -> bool {
    matches!(
        token,
        "is" | "are" | "was" | "were" | "be" | "been" | "being"
    )
}

/// A subject is the noun phrase that governs the claim: a fronted
/// prepositional phrase is an adjunct, a trailing one is not part of the
/// subject, and a possessive `'s` is a marker rather than a word.
fn canonical_subject(tokens: &[String]) -> Vec<String> {
    let mut start = 0;
    if tokens
        .first()
        .is_some_and(|token| adjunct_preposition(token))
        && let Some(at) = tokens
            .iter()
            .rposition(|token| crate::closure::is_determiner(token))
    {
        start = at + 1;
    }
    let mut end = tokens.len();
    for (index, token) in tokens.iter().enumerate().skip(start + 1) {
        if adjunct_preposition(token) && token != "of" {
            end = index;
            break;
        }
    }
    let pronoun = |token: &str| {
        matches!(
            token,
            "it" | "he"
                | "she"
                | "they"
                | "we"
                | "i"
                | "there"
                | "here"
                | "that"
                | "this"
                | "what"
                | "who"
                | "one"
                | "everyone"
                | "someone"
                | "nothing"
                | "something"
        )
    };
    let content =
        |token: &str| token.chars().all(|ch| ch.is_alphabetic()) && !crate::reader::stopword(token);
    let mut out = Vec::new();
    for (index, token) in tokens.iter().enumerate().take(end).skip(start) {
        if token == "s"
            && index > start
            && index + 1 < end
            && !pronoun(&tokens[index - 1])
            && content(&tokens[index - 1])
            && content(&tokens[index + 1])
        {
            continue;
        }
        out.push(token.clone());
    }
    out
}

fn adjunct_preposition(token: &str) -> bool {
    matches!(
        token,
        "on" | "in"
            | "at"
            | "by"
            | "from"
            | "with"
            | "for"
            | "during"
            | "after"
            | "before"
            | "since"
            | "until"
            | "under"
            | "over"
            | "according"
            | "as"
            | "of"
    )
}

fn subject_phrase(tokens: &[String]) -> String {
    let tokens = canonical_subject(tokens);
    let mut start = 0;
    let mut end = tokens.len();
    while start < end
        && !is_quantifier(&tokens[start])
        && (crate::reader::stopword(&tokens[start])
            || crate::closure::is_determiner(&tokens[start])
            || is_negator(&tokens[start]))
    {
        start += 1;
    }
    while end > start
        && (crate::closure::is_auxiliary(&tokens[end - 1]) || is_negator(&tokens[end - 1]))
    {
        end -= 1;
    }
    tokens[start..end].join(" ")
}

fn object_head(tokens: &[String]) -> String {
    tokens
        .iter()
        .find(|token| {
            !crate::reader::stopword(token)
                && !crate::closure::is_determiner(token)
                && !matches!(
                    token.as_str(),
                    "to" | "as"
                        | "around"
                        | "about"
                        | "on"
                        | "in"
                        | "from"
                        | "with"
                        | "for"
                        | "of"
                        | "at"
                        | "by"
                        | "into"
                        | "onto"
                )
        })
        .cloned()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::reply::ConsistencyKind;

    #[test]
    fn a_subject_drops_a_possessive_and_a_fronted_adjunct() {
        let tokens = |text: &str| crate::reader::tokenize(text);
        assert_eq!(
            canonical_subject(&tokens("the film 's rating")).join(" "),
            "the film rating"
        );
        assert_eq!(
            canonical_subject(&tokens("On Rotten Tomatoes the film")).join(" "),
            "film"
        );
        assert_eq!(
            canonical_subject(&tokens("the film on Rotten Tomatoes")).join(" "),
            "the film"
        );
        // A contraction is not a possessive marker.
        assert_eq!(
            canonical_subject(&tokens("she 's tall")).join(" "),
            "she s tall"
        );
    }

    #[test]
    fn a_small_document_is_checked_and_a_missing_one_abstains() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let scope = Scope {
            start: 1,
            end: 1,
            label: "whole document".to_string(),
        };
        let text = "=== page 1 ===\nThe door is open.\nThe door is not open.\n";
        let reply = check(
            "is this document logical?",
            Some(text),
            &scope,
            &wordnet,
            None,
            ConsistencyKind::Logical,
        )
        .expect("check");
        let rendered = reply.to_string();
        assert!(rendered.contains("no: 1 inconsistency"), "{rendered}");
        let missing = check(
            "is this document logical?",
            None,
            &scope,
            &wordnet,
            None,
            ConsistencyKind::Logical,
        )
        .expect("missing");
        assert_eq!(missing.outcome(), crate::query::Outcome::Unknown);
    }
}
