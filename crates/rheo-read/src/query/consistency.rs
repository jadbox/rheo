//! The state-consistency engine: read a document into state attributions and
//! relations, then apply one law over polarity, antonymy, and time.
//!
//! A *fact* says a subject is (or is not) in a state; an *event* says a subject
//! entered a state at a time; a *relation* says a subject did something, and
//! feeds only the narrative-contrast note. Contradiction is a subject required
//! to be in a state that a prior event ended, or in a state and its negation.
//! Event meaning lives in [`crate::state`]; the algebra knows only states,
//! antonymy, years, and one existence state.

use crate::patterns::is_copula_token as is_copula;
use std::collections::{BTreeMap, BTreeSet};

use unicode_segmentation::UnicodeSegmentation;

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

    let profile = std::env::var_os("RHEO_PROFILE").is_some();
    let read_start = std::time::Instant::now();
    let topic = document_topic(document, &scope, &verbs, wordnet);
    let mut reading = Reading::new();
    let mut bound_measurements = Vec::new();
    for page in crate::reader::pages(document) {
        if page.number < scope.start || page.number > scope.end {
            continue;
        }
        for sentence in crate::reader::sentences(&page.text) {
            // An argument's conclusion is derived, not asserted; it is not a
            // fact that can contradict a premise (`∴ S` is attributed).
            if rheo_reason::spec::is_conclusion(&sentence) {
                continue;
            }
            // A leading `When/If C, S` clause scopes the matrix: read `S` as
            // the claim and keep `C` as its condition. The split is the claim
            // reader's, so the two projections share one law.
            let (claim, condition) = match rheo_reason::spec::split_condition(&sentence) {
                Some((guard, matrix)) => (matrix, Some(rheo_reason::spec::condition_key(guard))),
                None => (sentence.as_str(), None),
            };
            let description = descriptive_subject(&sentence, &verbs, wordnet);
            let binding = Binding {
                description: description.as_deref(),
                topic: topic.as_deref(),
                condition: condition.as_deref(),
            };
            bound_measurements.extend(read_bound_measurements(&sentence, &verbs, wordnet, binding));
            read_sentence(
                claim,
                page.number,
                &verbs,
                wordnet,
                roster,
                binding,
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
    if profile {
        eprintln!(
            "    consistency read: {} ms",
            read_start.elapsed().as_millis()
        );
    }
    let discover_start = std::time::Instant::now();
    let groups = crate::exclusive::discover(document);
    let functional = crate::functions::discover(document);
    if profile {
        eprintln!(
            "    consistency discover: {} ms",
            discover_start.elapsed().as_millis()
        );
    }
    let analyze_start = std::time::Instant::now();
    let (mut pairs, temporal, contrasts) = analyze(
        &reading.facts,
        &reading.events,
        &reading.relations,
        wordnet,
        &groups,
        &functional,
    );
    pairs.extend(explicit_negation_pairs(document, &scope, &pairs));
    if profile {
        eprintln!(
            "    consistency analyze: {} ms",
            analyze_start.elapsed().as_millis()
        );
    }
    let numeric_start = std::time::Instant::now();
    let pair_count = pairs.len();
    let temporal_count = temporal.len();
    let contrast_count = contrasts.len();
    let aliases = appositive_aliases(document, &scope);
    let mut numeric = numeric_conflicts(document, &scope, &bound_measurements, &aliases);
    numeric.extend(event_date_conflicts(document, &scope, &aliases));
    let numeric_count = numeric.len();
    if reading.claims.is_empty() && numeric_count == 0 {
        return Ok(Reply::unknown(
            question,
            "no formalizable claims to compare; a document with no claims is not called logical",
        )
        .at(scope.clone()));
    }
    if profile {
        eprintln!(
            "    consistency numeric: {} ms",
            numeric_start.elapsed().as_millis()
        );
    }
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

/// Where the measurement frame stands on a text: the topic it found, how many
/// sentences it read, and the (entity, property) keys it produced. A
/// measurement aid, not part of the answer path.
#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct MeasurementView {
    pub topic: Option<String>,
    pub sentences: usize,
    pub keys: Vec<MeasurementKey>,
}

#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct MeasurementKey {
    pub entity: String,
    pub property: String,
    pub sentence: String,
}

#[doc(hidden)]
pub fn measurement_view(document: &str, wordnet: &WordNet) -> MeasurementView {
    let scope = Scope {
        start: 1,
        end: usize::MAX,
        label: "document".to_string(),
    };
    let verbs = verb_set(wordnet);
    let topic = document_topic(document, &scope, &verbs, wordnet);
    let mut sentences = 0;
    let mut keys = Vec::new();
    for page in crate::reader::pages(document) {
        for sentence in crate::reader::sentences(&page.text) {
            sentences += 1;
            let description = descriptive_subject(&sentence, &verbs, wordnet);
            let binding = Binding {
                description: description.as_deref(),
                topic: topic.as_deref(),
                condition: None,
            };
            for measurement in read_bound_measurements(&sentence, &verbs, wordnet, binding) {
                keys.push(MeasurementKey {
                    entity: measurement.entity,
                    property: measurement.property,
                    sentence: measurement.sentence,
                });
            }
        }
    }
    MeasurementView {
        topic,
        sentences,
        keys,
    }
}

/// A person is born once and dies once. Two sentences that name the same
/// person with the same life event and different dates contradict. The name is
/// the sentence's leading proper-name run; a missing name or date refuses.
/// Aliases the document itself asserts: `Stephen Bruner, better known as
/// Thundercat` maps the alias to the full name. A conflicting assertion drops
/// the alias rather than choosing. No string similarity is used.
fn appositive_aliases(document: &str, scope: &Scope) -> BTreeMap<String, String> {
    const CUES: [&str; 6] = [
        ", better known as",
        ", also known as",
        ", known as",
        ", better known by his stage name",
        ", better known by her stage name",
        ", better known by the name",
    ];
    let mut aliases: BTreeMap<String, String> = BTreeMap::new();
    let mut conflicts: BTreeSet<String> = BTreeSet::new();
    for page in crate::reader::pages(document) {
        if page.number < scope.start || page.number > scope.end {
            continue;
        }
        for sentence in crate::reader::sentences(&page.text) {
            let lower = sentence.to_lowercase();
            for cue in CUES {
                let Some(at) = lower.find(cue) else {
                    continue;
                };
                let Some(referent) = leading_name(&sentence[..at]) else {
                    continue;
                };
                let Some(alias) = leading_name(&sentence[at + cue.len()..]) else {
                    continue;
                };
                if alias == referent {
                    continue;
                }
                match aliases.get(&alias) {
                    Some(existing) if existing != &referent => {
                        conflicts.insert(alias);
                    }
                    _ => {
                        aliases.insert(alias, referent);
                    }
                }
            }
        }
    }
    for alias in conflicts {
        aliases.remove(&alias);
    }
    aliases
}

/// Two names for one entity when one's token sequence is a subsequence of the
/// other, both have at least two tokens, and they start with the same token:
/// `Sky Mexico` / `Sky Sports Mexico`. This is token containment, not string
/// similarity, and it never unifies two different heads.
fn first_token(text: &str) -> &str {
    let start = text
        .char_indices()
        .find(|(_, ch)| ch.is_alphanumeric())
        .map(|(at, _)| at)
        .unwrap_or(text.len());
    let rest = &text[start..];
    let end = rest
        .char_indices()
        .find(|(_, ch)| !ch.is_alphanumeric())
        .map(|(at, _)| at)
        .unwrap_or(rest.len());
    &rest[..end]
}

fn same_entity(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let tokens = |text: &str| -> Vec<String> {
        text.to_lowercase()
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_string)
            .collect()
    };
    let left_tokens = tokens(left);
    let right_tokens = tokens(right);
    if left_tokens.len() < 2 || right_tokens.len() < 2 || left_tokens[0] != right_tokens[0] {
        return false;
    }
    let (short, long) = if left_tokens.len() <= right_tokens.len() {
        (&left_tokens, &right_tokens)
    } else {
        (&right_tokens, &left_tokens)
    };
    let mut long = long.iter();
    short
        .iter()
        .all(|token| long.any(|candidate| candidate == token))
}

fn canonical_alias(entity: &str, aliases: &BTreeMap<String, String>) -> String {
    if let Some(canonical) = aliases.get(entity) {
        return canonical.clone();
    }
    for (alias, canonical) in aliases {
        if entity.len() > alias.len()
            && entity.ends_with(alias)
            && entity.as_bytes()[entity.len() - alias.len() - 1] == b' '
        {
            return canonical.clone();
        }
    }
    entity.to_string()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DateBound {
    Exact,
    After,
    Before,
}

fn date_bound(sentence: &str) -> DateBound {
    const MONTHS: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    let words = crate::reader::tokenize(sentence);
    let Some(month) = words
        .iter()
        .position(|word| MONTHS.contains(&word.as_str()))
    else {
        return DateBound::Exact;
    };
    if words[..month].iter().any(|word| word == "after") {
        DateBound::After
    } else if words[..month].iter().any(|word| word == "before") {
        DateBound::Before
    } else {
        DateBound::Exact
    }
}

fn event_dates_conflict(
    left: Date,
    left_bound: DateBound,
    right: Date,
    right_bound: DateBound,
) -> bool {
    let (Some(left), Some(right)) = (date_order(left), date_order(right)) else {
        return false;
    };
    use DateBound::*;
    match (left_bound, right_bound) {
        (Exact, Exact) => left != right,
        (Exact, After) => left <= right,
        (After, Exact) => right <= left,
        (Exact, Before) => left >= right,
        (Before, Exact) => right >= left,
        (After, Before) => left >= right,
        (Before, After) => right >= left,
        (After, After) | (Before, Before) => false,
    }
}

fn date_order(date: Date) -> Option<(u32, u8, u8)> {
    Some((date.year, date.month?, date.day?))
}

fn event_date_conflicts(
    document: &str,
    scope: &Scope,
    aliases: &BTreeMap<String, String>,
) -> Vec<NumericConflict> {
    let mut events: Vec<(String, String, Date, String)> = Vec::new();
    for page in crate::reader::pages(document) {
        if page.number < scope.start || page.number > scope.end {
            continue;
        }
        for sentence in crate::reader::sentences(&page.text) {
            let Some(name) = leading_name(&sentence).map(|name| canonical_alias(&name, aliases))
            else {
                continue;
            };
            let Some(date) = sentence_date(&sentence) else {
                continue;
            };
            let words = crate::reader::tokenize(&sentence);
            let event = if words.iter().any(|word| word == "born") {
                "born"
            } else if words
                .iter()
                .any(|word| matches!(word.as_str(), "died" | "succumbed"))
            {
                "died"
            } else {
                continue;
            };
            events.push((name, event.to_string(), date, sentence));
        }
    }
    let mut out = Vec::new();
    for (index, left) in events.iter().enumerate() {
        for right in events.iter().skip(index + 1) {
            if left.0 != right.0 || left.1 != right.1 {
                continue;
            }
            let left_bound = date_bound(&left.3);
            let right_bound = date_bound(&right.3);
            if !event_dates_conflict(left.2, left_bound, right.2, right_bound) {
                continue;
            }
            out.push(NumericConflict {
                kind: "event_date".to_string(),
                section: left.1.clone(),
                sentence: format!("{} || {}", left.3, right.3),
                detail: format!("{}: {:?} vs {:?}", left.0, left.2, right.2),
            });
        }
    }
    out
}

fn leading_name(sentence: &str) -> Option<String> {
    let words = crate::reader::split_words(sentence);
    let mut run = Vec::new();
    for (index, word) in words.iter().enumerate() {
        let capitalized = word.chars().next().is_some_and(|ch| ch.is_uppercase());
        if index == 0 {
            run.push(word.clone());
            continue;
        }
        if capitalized {
            run.push(word.clone());
        } else {
            break;
        }
    }
    if run.len() < 2
        && run
            .first()
            .is_none_or(|word| crate::reader::stopword(&word.to_lowercase()))
    {
        return None;
    }
    Some(normalize(&run.join(" ")))
}

fn numeric_conflicts(
    document: &str,
    scope: &Scope,
    measurements: &[BoundMeasurement],
    aliases: &BTreeMap<String, String>,
) -> Vec<NumericConflict> {
    let text = scoped_text(document, scope);
    let audit = rheo_prose_audit::audit(&text);
    let mut out = Vec::new();
    for finding in audit.findings {
        match finding {
            rheo_prose_audit::Finding::DimensionError {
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
            rheo_prose_audit::Finding::Overrun(overrun) => out.push(NumericConflict {
                kind: "overrun".to_string(),
                section: overrun.unit.clone(),
                sentence: String::new(),
                detail: format!(
                    "total {} exceeds limit {}",
                    overrun.total_text(),
                    overrun.limit_text()
                ),
            }),
            rheo_prose_audit::Finding::Unattributed { unit, bounds } => out.push(NumericConflict {
                kind: "unattributed_bound".to_string(),
                section: unit,
                sentence: String::new(),
                detail: format!("{} competing bounds", bounds.len()),
            }),
        }
    }
    out.extend(quantity_conflicts(measurements, aliases));
    out.extend(stated_difference_conflicts(document, scope));
    out.extend(headline_total_conflicts(document, scope));
    out.extend(count_discrepancy_conflicts(document, scope));
    out
}

/// Detect conflicting exact counts governed by the same verb stem and counted
/// noun across passages (for example `enrolling 240 adult patients` vs
/// `enrolled 220 patients`). Labelled `count_discrepancy` rather than a hard
/// logical contradiction because the difference may reflect attrition, a
/// subset, or a revision across sections.
fn count_discrepancy_conflicts(document: &str, scope: &Scope) -> Vec<NumericConflict> {
    fn verb_stem(word: &str) -> Option<String> {
        let lower = word.to_ascii_lowercase();
        if lower.len() >= 6 && lower.ends_with("ing") {
            Some(lower[..lower.len() - 3].to_string())
        } else if lower.len() >= 5 && lower.ends_with("ed") {
            Some(lower[..lower.len() - 2].to_string())
        } else {
            None
        }
    }
    const SKIP_MODIFIERS: &[&str] = &[
        "total", "about", "approximately", "roughly", "around", "nearly", "almost", "only",
        "adult", "new", "active", "eligible", "unique", "distinct", "remaining", "healthy",
        "human", "male", "female", "older", "younger", "additional", "valid", "tested",
    ];
    type CountEntry = (usize, i64, String);
    let mut seen: BTreeMap<(String, String), Vec<CountEntry>> = BTreeMap::new();
    for page in crate::reader::pages(document) {
        if page.number < scope.start || page.number > scope.end {
            continue;
        }
        for sentence in crate::reader::sentences(&page.text) {
            let compact = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
            let tokens: Vec<String> = compact
                .split_whitespace()
                .map(|w| w.trim_matches(|ch: char| !ch.is_alphanumeric() && ch != ',').to_ascii_lowercase())
                .filter(|w| !w.is_empty())
                .collect();
            for i in 0..tokens.len() {
                let Some(stem) = verb_stem(&tokens[i]) else {
                    continue;
                };
                if tokens.get(i + 1).is_none() {
                    continue;
                }
                let raw_num = tokens[i + 1].replace(',', "");
                if raw_num.is_empty() || !raw_num.chars().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                let Ok(value) = raw_num.parse::<i64>() else {
                    continue;
                };
                if value <= 1 {
                    continue;
                }
                // Find the counted noun within 1..=2 tokens after the number.
                let mut noun: Option<&str> = None;
                for offset in 2..=3 {
                    if let Some(tok) = tokens.get(i + offset)
                        && tok.len() >= 4
                        && !SKIP_MODIFIERS.contains(&tok.as_str())
                        && !crate::reader::stopword(tok)
                    {
                        noun = Some(tok.as_str());
                        break;
                    }
                }
                if let Some(noun) = noun {
                    let key = (stem.clone(), noun.to_string());
                    seen.entry(key).or_default().push((page.number, value, compact.clone()));
                }
            }
        }
    }
    let mut conflicts = Vec::new();
    for ((stem, noun), entries) in seen {
        if entries.len() < 2 {
            continue;
        }
        let first = &entries[0];
        if let Some(other) = entries.iter().skip(1).find(|item| item.1 != first.1) {
            conflicts.push(NumericConflict {
                kind: "count_discrepancy".to_string(),
                section: format!("{stem} {noun}"),
                sentence: format!("p{}: {} | p{}: {}", first.0, first.2, other.0, other.2),
                detail: format!(
                    "differing counts for `{stem} ... {noun}`: {} (p{}) vs {} (p{}) — may reflect attrition, subset, revision, or error",
                    first.1, first.0, other.1, other.0
                ),
            });
        }
    }
    conflicts
}

/// Exact headline-total vs itemized-sum check over currency amounts (`$`, `€`,
/// `£`, `USD`, `EUR`, `GBP`) in the scoped text. Zero domain vocabulary: compares
/// an unambiguous total sentence (`total`, `combined`, `sum`, `in total`,
/// `grand total`, `overall`, `altogether`) against the exact rational sum of
/// itemized amounts in the same currency, skipping hedged/approximate sentences.
fn headline_total_conflicts(document: &str, scope: &Scope) -> Vec<NumericConflict> {
    use rheo_math::exact::{Exact, format_exact};

    const TOTAL_CUES: &[&str] = &[
        "grand total",
        "in total",
        "total ",
        "combined ",
        "altogether",
        "sum of",
        "overall budget",
        "overall total",
        "overall cost",
        "totals ",
    ];
    const HEDGE_CUES: &[&str] = &[
        "about ",
        "approximately ",
        "roughly ",
        "around ",
        "nearly ",
        "almost ",
        "up to ",
        "at least ",
        "at most ",
    ];

    fn parse_exact_decimal(raw: &str) -> Option<Exact> {
        let cleaned = raw.replace(',', "");
        if cleaned.is_empty() || !cleaned.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return None;
        }
        rheo_math::exact::parse(&cleaned).ok()
    }

    fn extract_currency_amounts(sentence: &str) -> Vec<(&'static str, Exact)> {
        let mut found = Vec::new();
        let bytes = sentence.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let symbol = match sentence[i..].chars().next() {
                Some('$') => Some(("$", 1usize)),
                Some('€') => Some(("EUR", '€'.len_utf8())),
                Some('£') => Some(("GBP", '£'.len_utf8())),
                _ => None,
            };
            if let Some((currency, width)) = symbol {
                let start = i + width;
                let mut end = start;
                while end < bytes.len()
                    && (bytes[end].is_ascii_digit() || bytes[end] == b',' || bytes[end] == b'.')
                {
                    end += 1;
                }
                let raw = sentence[start..end].trim_end_matches(['.', ',']);
                if !raw.is_empty() && let Some(val) = parse_exact_decimal(raw) {
                    found.push((currency, val));
                    i = end;
                    continue;
                }
            }
            i += sentence[i..].chars().next().map_or(1, char::len_utf8);
        }
        found
    }

    struct CurrencyEntry {
        page: usize,
        sentence: String,
        value: Exact,
        is_total: bool,
    }

    let mut by_currency: BTreeMap<&'static str, Vec<CurrencyEntry>> = BTreeMap::new();
    for page in crate::reader::pages(document) {
        if page.number < scope.start || page.number > scope.end {
            continue;
        }
        for sentence in crate::reader::sentences(&page.text) {
            let lower = sentence.to_ascii_lowercase();
            if HEDGE_CUES.iter().any(|cue| lower.contains(cue)) {
                continue;
            }
            let amounts = extract_currency_amounts(&sentence);
            if amounts.is_empty() {
                continue;
            }
            let is_total = TOTAL_CUES.iter().any(|cue| lower.contains(cue));
            for (currency, value) in amounts {
                by_currency.entry(currency).or_default().push(CurrencyEntry {
                    page: page.number,
                    sentence: sentence.split_whitespace().collect::<Vec<_>>().join(" "),
                    value,
                    is_total,
                });
            }
        }
    }

    let mut conflicts = Vec::new();
    for (currency, entries) in by_currency {
        let totals: Vec<&CurrencyEntry> = entries.iter().filter(|e| e.is_total).collect();
        let items: Vec<&CurrencyEntry> = entries.iter().filter(|e| !e.is_total).collect();
        if totals.len() != 1 || items.len() < 2 {
            continue;
        }
        let headline = totals[0];
        let sum = items
            .iter()
            .fold(Exact::from_integer(0.into()), |acc, item| acc + item.value.clone());
        if sum != headline.value {
            let diff = sum.clone() - headline.value.clone();
            let item_list = items
                .iter()
                .map(|item| format!("{currency}{}", format_exact(&item.value)))
                .collect::<Vec<_>>()
                .join(" + ");
            conflicts.push(NumericConflict {
                kind: "sum_mismatch".to_string(),
                section: currency.to_string(),
                sentence: format!("p{}: {}", headline.page, headline.sentence),
                detail: format!(
                    "stated total {currency}{} does not equal itemized sum {currency}{} ({item_list}; delta {currency}{})",
                    format_exact(&headline.value),
                    format_exact(&sum),
                    format_exact(&diff),
                ),
            });
        }
    }
    conflicts
}

/// Catch explicit positive/negative sentence pairs whose verb uses `do not` /
/// `shall not` / `must not` / `may not` / `will not` negation (`X last for 3
/// years` vs `X do not last for 3 years`), ignoring leading section headings
/// like `2. Term. `. Skips pairs already recorded by `analyze`.
fn explicit_negation_pairs(
    document: &str,
    scope: &Scope,
    existing: &[Inconsistency],
) -> Vec<Inconsistency> {
    const NEG_CUES: &[&str] = &[
        " do not ",
        " does not ",
        " did not ",
        " shall not ",
        " must not ",
        " may not ",
        " will not ",
        " cannot ",
        " can not ",
    ];
    let strip_leading_heading = |sentence: &str| -> String {
        let mut s = sentence.trim();
        // Strip leading `2. ` or `2. Term. ` style numbered labels.
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i > 0 && bytes.get(i) == Some(&b'.') {
            s = s[i + 1..].trim_start();
            if let Some((head, tail)) = s.split_once(". ") {
                let words = head.split_whitespace().count();
                if (1..=3).contains(&words) && head.chars().next().is_some_and(char::is_uppercase) {
                    s = tail.trim_start();
                }
            }
        }
        s.to_string()
    };
    let normalize_clause = |sentence: &str| -> (String, bool) {
        let stripped = strip_leading_heading(sentence);
        let lower = stripped
            .to_ascii_lowercase()
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let mut padded = format!(" {lower} ");
        let mut negative = false;
        for cue in NEG_CUES {
            if padded.contains(cue) {
                padded = padded.replace(cue, " ");
                negative = true;
            }
        }
        let key = padded.split_whitespace().collect::<Vec<_>>().join(" ");
        (key, negative)
    };
    let mut positives: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut negatives: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for page in crate::reader::pages(document) {
        if page.number < scope.start || page.number > scope.end {
            continue;
        }
        for sentence in crate::reader::sentences(&page.text) {
            let compact = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
            let (key, negative) = normalize_clause(&compact);
            if key.split_whitespace().count() < 3 {
                continue;
            }
            if negative {
                negatives.entry(key).or_insert((page.number, compact));
            } else {
                positives.entry(key).or_insert((page.number, compact));
            }
        }
    }
    let mut out = Vec::new();
    for (key, (pos_page, pos_sent)) in positives {
        if let Some((neg_page, neg_sent)) = negatives.get(&key) {
            let dup = existing.iter().any(|item| {
                item.positive.quote == pos_sent && item.negative.quote == *neg_sent
            });
            if !dup {
                out.push(Inconsistency {
                    positive: evidence(pos_page, &pos_sent),
                    negative: evidence(*neg_page, neg_sent),
                    revision: false,
                });
            }
        }
    }
    out
}

/// A document that states the same difference with two different values is
/// contradictory. The arithmetic of the durations is not the judgment — the
/// pair's own stated values are, so two arithmetically wrong but equal
/// statements stay consistent.
fn stated_difference_conflicts(document: &str, scope: &Scope) -> Vec<NumericConflict> {
    let mut statements: Vec<(String, i64)> = Vec::new();
    for page in crate::reader::pages(document) {
        if page.number < scope.start || page.number > scope.end {
            continue;
        }
        for sentence in crate::reader::sentences(&page.text) {
            let words = crate::reader::split_words(&sentence);
            if !words.iter().any(|word| word == "difference") {
                continue;
            }
            for pair in words.windows(2) {
                let (number, unit) = (pair[0].as_str(), pair[1].as_str());
                if (unit == "second" || unit == "seconds")
                    && let Ok(value) = number.parse::<i64>()
                {
                    statements.push((sentence.clone(), value));
                }
            }
        }
    }
    let Some((_, first)) = statements.first() else {
        return Vec::new();
    };
    for (sentence, stated) in statements.iter().skip(1) {
        if *stated != *first {
            return vec![NumericConflict {
                kind: "difference".to_string(),
                section: "time".to_string(),
                sentence: sentence.clone(),
                detail: format!("the stated differences disagree: {first} vs {stated} seconds"),
            }];
        }
    }
    Vec::new()
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bound {
    Exact,
    AtMost { strict: bool },
    AtLeast { strict: bool },
    Approx,
}

/// One measured value, bound to the entity it describes. Two measurements
/// conflict only when they share an entity and a property.
#[derive(Debug, Clone)]
struct BoundMeasurement {
    entity: String,
    property: String,
    value: rheo_math::exact::Exact,
    bound: Bound,
    /// The date the sentence states, if exactly one. Two measurements compare
    /// only when their dates overlap.
    date: Option<Date>,
    sentence: String,
}

/// A stated date: `March 23, 2014` or `2014`. A year alone is the whole year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Date {
    year: u32,
    month: Option<u8>,
    day: Option<u8>,
}

fn sentence_date(sentence: &str) -> Option<Date> {
    const MONTHS: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    let words = crate::reader::tokenize(sentence);
    let years: Vec<(usize, u32)> = words
        .iter()
        .enumerate()
        .filter_map(|(index, word)| {
            if word.len() != 4 || !word.chars().all(|ch| ch.is_ascii_digit()) {
                return None;
            }
            let year: u32 = word.parse().ok()?;
            (1900..=2099).contains(&year).then_some((index, year))
        })
        .collect();
    // Two years or two months make the sentence's date ambiguous.
    let [(year_index, year)] = years.as_slice() else {
        return None;
    };
    let months: Vec<(usize, u8)> = words
        .iter()
        .enumerate()
        .filter_map(|(index, word)| {
            MONTHS
                .iter()
                .position(|month| month == word)
                .map(|month| (index, month as u8 + 1))
        })
        .collect();
    let [(month_index, month)] = months.as_slice() else {
        return Some(Date {
            year: *year,
            month: None,
            day: None,
        });
    };
    let day = words.iter().enumerate().find_map(|(index, word)| {
        if index == *year_index || index.abs_diff(*month_index) != 1 {
            return None;
        }
        let digits = word
            .trim_end_matches("st")
            .trim_end_matches("nd")
            .trim_end_matches("rd")
            .trim_end_matches("th");
        let value: u32 = digits.parse().ok()?;
        (1..=31).contains(&value).then_some(value as u8)
    });
    Some(Date {
        year: *year,
        month: Some(*month),
        day,
    })
}

/// Undated measurements are valid throughout; dated ones only where they
/// overlap. `March 2014` and `March 23, 2014` overlap; `2014` and `2015` do not.
fn dates_overlap(left: Option<Date>, right: Option<Date>) -> bool {
    let (Some(left), Some(right)) = (left, right) else {
        return true;
    };
    left.year == right.year
        && left.month.zip(right.month).is_none_or(|(a, b)| a == b)
        && left.day.zip(right.day).is_none_or(|(a, b)| a == b)
}

/// A critic's review and a review are one count. The merge happens at
/// comparison so a raw `critic` measurement still reads as itself in a view.
fn canonical_property(property: &str) -> String {
    match property {
        "critic" | "reviewer" => "review".to_string(),
        // A closed British/American spelling table: one property, not a guess.
        "theatre" | "theater" => "theater".to_string(),
        "centre" | "center" => "center".to_string(),
        "metre" | "meter" => "meter".to_string(),
        "litre" | "liter" => "liter".to_string(),
        "fibre" | "fiber" => "fiber".to_string(),
        // One measure under several adverbs/nouns: a worldwide total is a
        // total. A closed table, not a similarity.
        "globally" | "worldwide" | "overall" => "total".to_string(),
        _ => property.to_string(),
    }
}

/// The scope a measurement declares: `measured on tmpagent/ts` ->
/// `tmpagent/ts`. Only an explicit `measured on` names one; an incidental
/// `on Metacritic` is a source, not a measurement's scope.
fn quantity_scope(sentence: &str) -> Option<String> {
    let lower = sentence.to_ascii_lowercase();
    let at = lower.find("measured on ")?;
    let tail = &sentence[at + "measured on ".len()..];
    let end = tail.find([':', ',', '.']).unwrap_or(tail.len());
    let phrase = tail[..end].trim();
    (!phrase.is_empty() && phrase.split_whitespace().count() <= 5)
        .then(|| phrase.to_ascii_lowercase())
}

fn quantity_conflicts(
    measurements: &[BoundMeasurement],
    aliases: &BTreeMap<String, String>,
) -> Vec<NumericConflict> {
    let measurements: Vec<BoundMeasurement> = measurements
        .iter()
        .cloned()
        .map(|mut measurement| {
            measurement.entity = canonical_alias(&measurement.entity, aliases);
            measurement.property = canonical_property(&measurement.property);
            measurement
        })
        .collect();
    let mut counts: std::collections::BTreeMap<(&str, &str, &str), usize> =
        std::collections::BTreeMap::new();
    for measurement in &measurements {
        *counts
            .entry((
                measurement.sentence.as_str(),
                measurement.entity.as_str(),
                measurement.property.as_str(),
            ))
            .or_default() += 1;
    }
    let mut out = Vec::new();
    for (index, left) in measurements.iter().enumerate() {
        for right in measurements.iter().skip(index + 1) {
            // Two measurements compare only when they measure the same thing:
            // the same subject (exactly, after aliasing), the same scope
            // (`on tmpagent/ts` is not `on the workspace`), the same property.
            if left.sentence == right.sentence
                || left.entity != right.entity
                || quantity_scope(&left.sentence) != quantity_scope(&right.sentence)
                || left.property != right.property
                || !dates_overlap(left.date, right.date)
            {
                continue;
            }
            let left_key = (
                left.sentence.as_str(),
                left.entity.as_str(),
                left.property.as_str(),
            );
            let right_key = (
                right.sentence.as_str(),
                right.entity.as_str(),
                right.property.as_str(),
            );
            if counts[&left_key] > 1 || counts[&right_key] > 1 {
                continue;
            }
            if bounds_conflict(left.bound, right.bound, &left.value, &right.value) {
                out.push(NumericConflict {
                    kind: "quantity_range".to_string(),
                    section: left.property.clone(),
                    sentence: format!("{} || {}", left.sentence, right.sentence),
                    detail: format!(
                        "{}: {} vs {}: {}",
                        left.entity,
                        bound_text(left),
                        right.entity,
                        bound_text(right)
                    ),
                });
            }
        }
    }
    out
}

/// The proper name a subject contains: the last capitalized run, accepted
/// when it is a multiword name or follows a common-noun description
/// (`the film Paranoia` -> `paranoia`, `the YouTube channel ChuChu TV` ->
/// `chuchu tv`). A type-free rule: it reads case, not subject matter.
/// Platform brands and the category nouns they type. `T-Series YouTube channel`
/// names the channel `T-Series`; `YouTube channel` alone names no work.
const PLATFORM_BRANDS: [&str; 10] = [
    "youtube",
    "facebook",
    "twitter",
    "instagram",
    "tiktok",
    "spotify",
    "netflix",
    "amazon",
    "google",
    "apple",
];
const CATEGORY_NOUNS: [&str; 12] = [
    "channel",
    "film",
    "album",
    "song",
    "game",
    "book",
    "company",
    "network",
    "website",
    "magazine",
    "newspaper",
    "show",
];

fn entity_name(sentence: &str, start: usize, end: usize) -> Option<String> {
    let raw = crate::reader::split_words(sentence);
    if end > raw.len() || start >= end {
        return None;
    }
    let mut words: &[String] = &raw[start..end];
    // `<Name> <brand> <category>`: the brand and category are the type, not the
    // name. A name after the category (`The YouTube channel Chuchu TV`) is not
    // affected because the category is not at the end.
    if words.len() >= 2 {
        let last = words[words.len() - 1].to_lowercase();
        let previous = words[words.len() - 2].to_lowercase();
        if CATEGORY_NOUNS.contains(&last.as_str()) && PLATFORM_BRANDS.contains(&previous.as_str()) {
            words = &words[..words.len() - 2];
        }
    }
    let capitalized = |index: usize| {
        words[index]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_uppercase())
    };
    let mut best: Option<(usize, usize)> = None;
    let mut index = 0;
    while index < words.len() {
        if !capitalized(index) {
            index += 1;
            continue;
        }
        let mut run_end = index;
        while run_end < words.len() && capitalized(run_end) {
            run_end += 1;
        }
        let length = run_end - index;
        let after_description = index > 0 && !capitalized(index - 1);
        let determiner = words[..index]
            .iter()
            .any(|word| crate::closure::is_determiner(&word.to_lowercase()));
        if length >= 2 || (after_description && determiner) {
            best = Some((index, run_end));
        }
        index = run_end;
    }
    let (index, run_end) = best?;
    // `T-Series` is one hyphenated name; the source says so.
    let joined = words[index..run_end].join(" ");
    let hyphen = words[index..run_end].join("-");
    let name = if sentence.to_lowercase().contains(&hyphen.to_lowercase()) {
        hyphen
    } else {
        joined
    };
    Some(normalize(&name))
}

/// The subject a measurement belongs to. A finite auxiliary (`has sold`,
/// `has been certified`) is the clause's verb; a later participle
/// (`combined sales`) is not. Without an auxiliary, the main verb decides.
fn clause_subject(
    sentence: &str,
    words: &[String],
    verbs: &BTreeSet<String>,
    wordnet: &WordNet,
    binding: Binding<'_>,
) -> Option<String> {
    // A fronted adjunct ends at its comma when a clause with a verb follows:
    // `Averaged over 100 critics , the film Paranoia rated …` and
    // `Before 2016 , Arsenal contested …`. A comma followed by an appositive
    // (`Rotten Tomatoes , a review aggregator , reports …`) is not a clause
    // boundary; the subject stays before it.
    if let Some(tail) = fronted_clause(sentence, verbs, wordnet) {
        let tokens = crate::reader::tokenize(tail);
        if let Some(subject) = clause_subject(tail, &tokens, verbs, wordnet, binding) {
            return Some(subject);
        }
    }
    // `Based on 37 reviews it was rated 68%`: a fronted review phrase with no
    // comma. The subject is the first pronoun or definite noun after the
    // phrase; the phrase itself is an adjunct, not the subject.
    if words.first().map(String::as_str) == Some("based")
        && words.get(1).map(String::as_str) == Some("on")
        && let Some(at) = (2..words.len())
            .find(|index| is_unresolved_pronoun(&words[*index]) || words[*index] == "the")
    {
        // A sentence-initial pronoun after the phrase is the subject; the
        // copula path may have no finite main verb (`was rated`).
        if is_unresolved_pronoun(&words[at]) {
            let subject = binding
                .topic
                .map(str::to_string)
                .unwrap_or_else(|| words[at].clone());
            return (!is_unresolved_pronoun(&subject)).then_some(subject);
        }
        let tail = words[at..].join(" ");
        let tokens = crate::reader::tokenize(&tail);
        if let Some(subject) = clause_subject(&tail, &tokens, verbs, wordnet, binding) {
            return Some(subject);
        }
    }
    let fronted = temporal_fronted_end(sentence, words).unwrap_or(0);
    let auxiliary = words
        .iter()
        .enumerate()
        .find(|(index, word)| *index >= fronted && matches!(word.as_str(), "has" | "have" | "had"))
        .map(|(index, _)| index);
    let main = main_verb_from(sentence, words, verbs, wordnet, fronted).map(|(index, _)| index);
    let index = match (auxiliary, main) {
        (Some(auxiliary), Some(main)) => auxiliary.min(main),
        (Some(auxiliary), None) => auxiliary,
        (None, Some(main)) => main,
        // A copula after a temporal phrase (`the film is projected to …`)
        // carries the subject. This fallback is confined to that case; the
        // broad version cost 19 rows.
        (None, None) if fronted > 0 => {
            let offset = words[fronted.min(words.len())..]
                .iter()
                .position(|word| matches!(word.as_str(), "is" | "are" | "was" | "were"))?;
            fronted + offset
        }
        (None, None) => return None,
    };
    let index = finite_index(words, index);
    let (start, mut end) = subject_bounds(sentence, words, index);
    // A pronoun is the subject before any stopword stripping; it binds to the
    // document's topic when there is one.
    if let Some(pronoun) = words.get(start).filter(|word| is_unresolved_pronoun(word)) {
        let subject = binding
            .topic
            .map(str::to_string)
            .unwrap_or_else(|| (*pronoun).clone());
        return (!is_unresolved_pronoun(&subject)).then_some(subject);
    }
    let phrase = strip_subject(words, start, &mut end);
    let subject = match entity_name(sentence, start, end) {
        Some(name) => name,
        // A clause is not an entity: `The biggest attendance was 62,241fans`.
        // The document topic is the measurement's subject when the sentence
        // names no subject of its own.
        None if clause_like(&phrase) => binding.topic.map(str::to_string).unwrap_or(phrase),
        None => phrase,
    };
    let subject = binding.bind(core_subject(&normalize(&subject)));
    (!subject.is_empty() && !is_unresolved_pronoun(&subject)).then_some(subject)
}

/// A phrase with a digit or more than four words is a clause, not a name.
fn clause_like(phrase: &str) -> bool {
    phrase.chars().any(|ch| ch.is_ascii_digit()) || phrase.split_whitespace().count() > 4
}

fn bound_text(measurement: &BoundMeasurement) -> String {
    let value = rheo_math::exact::format_exact(&measurement.value);
    match measurement.bound {
        Bound::Exact => value,
        Bound::AtMost { strict } => format!("{}{value}", if strict { "<" } else { "<=" }),
        Bound::AtLeast { strict } => format!("{}{value}", if strict { ">" } else { ">=" }),
        Bound::Approx => format!("~{value}"),
    }
}

/// Word indices that a `$` immediately precedes. The splitter drops the
/// symbol, so count words around it instead.
fn currency_indices(sentence: &str) -> BTreeSet<usize> {
    let mut words = 0usize;
    let mut out = BTreeSet::new();
    for segment in sentence.split_word_bounds() {
        if segment.contains('$') {
            out.insert(words);
        } else if segment.chars().any(|ch| ch.is_alphanumeric()) {
            words += 1;
        }
    }
    out
}

/// The measure a currency amount belongs to: the PP after it (`in North
/// America` -> `america`, `on its first day` -> `day`) when a preposition
/// follows, otherwise the fronted PP (`In its opening weekend, …` ->
/// `weekend`), otherwise `dollar`.
fn currency_property(sentence: &str, words: &[String], index: usize) -> String {
    let content = |word: &String| content_word(word) && !scale(word).is_some();
    // `$3.6 million on its first day`: a scaled amount in a **temporal**
    // adjunct measures that unit (`day`), not the scale or a nearby noun. Only
    // a temporal preposition and a temporal unit enter; `from its Thursday
    // preview screenings` is not this frame.
    if words
        .get(index + 1)
        .is_some_and(|word| scale(word).is_some())
        && words
            .get(index + 2)
            .is_some_and(|next| matches!(next.as_str(), "on" | "in" | "during" | "by"))
    {
        let unit = words[index + 2..].iter().take(6).find(|word| {
            matches!(
                word.as_str(),
                "day"
                    | "days"
                    | "week"
                    | "weeks"
                    | "weekend"
                    | "month"
                    | "months"
                    | "year"
                    | "years"
            )
        });
        if let Some(unit) = unit {
            return unit.trim_end_matches('s').to_string();
        }
    }
    // A location adjunct keeps its preposition: `outside North America` and
    // `other territories` are one international quantity; `in North America`
    // is that place. A temporal adjunct (`on its first day`) is handled above.
    let window: Vec<&str> = words[index + 1..]
        .iter()
        .take(6)
        .map(String::as_str)
        .collect();
    if window
        .iter()
        .any(|word| matches!(*word, "outside" | "international" | "other"))
    {
        return "international".to_string();
    }
    let after = words.get(index + 1);
    let preposition = after.is_some_and(|next| adjunct_preposition(next));
    if preposition {
        let window: Vec<&String> = words[index + 1..]
            .iter()
            .take(4)
            .filter(|word| content(word))
            .collect();
        if let Some(last) = window.last() {
            return normalize(last);
        }
    }
    // `budget of $N`, `worldwide total of $N`: the noun before `of` names the
    // quantity. The fronted fallback must not take a word from an earlier
    // clause (a worldwide total is not North America).
    if index >= 2
        && words.get(index - 1).map(String::as_str) == Some("of")
        && let Some(noun) = words[..index - 1].iter().rev().find(|word| content(word))
    {
        return normalize(noun);
    }
    let fronted = comma_positions(sentence)
        .into_iter()
        .find(|position| *position > 0 && *position < index)
        .unwrap_or(0);
    if let Some(last) = words[..fronted].iter().rev().find(|word| content(word)) {
        return normalize(last);
    }
    if let Some(last) = words[index + 1..]
        .iter()
        .take(4)
        .rfind(|word| content(word))
    {
        return normalize(last);
    }
    "dollar".to_string()
}

/// `average rating of 6.3/10` -> `average rating/10` for the first number
/// after the phrase. A bare number elsewhere is not this property.
/// A rating score `N/10` is one property whatever its wording: `average
/// rating of 3.8/10` and `rated under 3.75/10` compare. The denominator stays
/// in the key, so scores on different scales never meet.
fn average_rating_property(words: &[String], index: usize, framed: bool) -> Option<String> {
    let denominator = words
        .get(index + 1)
        .filter(|word| !word.is_empty() && word.chars().all(|ch| ch.is_ascii_digit()));
    // The literal phrase takes the first number after it, denominator optional.
    let phrase = words
        .windows(2)
        .position(|pair| pair[0] == "average" && pair[1] == "rating")
        .and_then(|at| {
            (at + 2..words.len())
                .find(|candidate| words[*candidate].starts_with(|ch: char| ch.is_ascii_digit()))
        });
    if phrase == Some(index) {
        return Some(match denominator {
            Some(denominator) => format!("average rating/{denominator}"),
            None => "average rating".to_string(),
        });
    }
    // A frame the sentence already names (`a score of 60/100`) owns the
    // number; a broad cue must not override it.
    if framed {
        return None;
    }
    // Another rating cue is a score only with a denominator (`rated 3.75/10`);
    // without one, `rated 14 %` and `127 critics` are not ratings.
    let cue = words[..index].iter().rev().take(4).any(|word| {
        matches!(
            word.as_str(),
            "average" | "rating" | "rated" | "rate" | "score" | "scored"
        )
    });
    let denominator = denominator?;
    cue.then(|| format!("average rating/{denominator}"))
}

/// `<Source> reports that <clause>`: a reporting verb attributes the clause;
/// the measured entity is a name in **object position** in that clause
/// (`given Paranoia a positive review`), not the source. A name after a
/// preposition (`died in Paris`) is not an object and does not bind.
fn reported_object(
    sentence: &str,
    words: &[String],
    verbs: &BTreeSet<String>,
    wordnet: &WordNet,
) -> Option<String> {
    const REPORTING: [&str; 12] = [
        "reports", "reported", "notes", "noted", "states", "stated", "says", "said", "writes",
        "wrote", "claims", "claimed",
    ];
    let at = words
        .iter()
        .position(|word| REPORTING.contains(&word.as_str()))?;
    if words.get(at + 1).map(String::as_str) != Some("that") {
        return None;
    }
    // The same normalization as the token list, or `%` -> `percent` would
    // shift every index after it.
    let normalized = normalize_numbers(sentence).replace('%', " percent ");
    let raw = crate::reader::split_words(&normalized);
    for index in at + 2..words.len().min(raw.len()) {
        if crate::reader::stopword(&words[index])
            || !raw[index].chars().next().is_some_and(char::is_uppercase)
        {
            continue;
        }
        let Some(previous) = index.checked_sub(1).and_then(|at| words.get(at)) else {
            continue;
        };
        // A name after a preposition is an adjunct (`died in Paris`), not the
        // reported object. A name after a verb or a common noun is the object
        // (`given Paranoia …`, `the film Paranoia …`). `given` and `made` are
        // in the reader's stopword list but are verbs here, so the adjunct
        // test is a closed preposition list, not `stopword`.
        const ADJUNCT: [&str; 21] = [
            "in", "at", "on", "for", "of", "by", "with", "from", "to", "during", "after", "before",
            "since", "under", "over", "into", "through", "against", "across", "near", "around",
        ];
        if ADJUNCT.contains(&previous.as_str()) {
            continue;
        }
        let lemma = wordnet.inflected_lemma(previous);
        // `given Paranoia a positive review`: a ditransitive cue whose object
        // carries the work name.
        let attached = verbs.contains(previous)
            || wordnet.verb_lemmas().contains(&lemma)
            || wordnet.is_noun(previous)
            || matches!(
                previous.as_str(),
                "given" | "gave" | "give" | "granted" | "awarded" | "handed" | "named" | "called"
            );
        if !attached {
            continue;
        }
        let mut run = Vec::new();
        for (offset, word) in raw[index..].iter().take(4).enumerate() {
            if offset == 0 || word.chars().next().is_some_and(char::is_uppercase) {
                run.push(word.clone());
            } else {
                break;
            }
        }
        return Some(normalize(&run.join(" ")));
    }
    None
}

/// A release statement is a dated measurement: `will be released on 25
/// November 2015`. Two dates for the document's work contradict.
fn release_measurement(
    sentence: &str,
    date: Option<Date>,
    topic: Option<&str>,
    subject: Option<&str>,
) -> Option<BoundMeasurement> {
    let date = date?;
    let released = sentence
        .to_lowercase()
        .split(|ch: char| !ch.is_alphabetic())
        .any(|word| matches!(word, "release" | "released" | "releases"));
    if !released {
        return None;
    }
    let entity = topic.or(subject)?;
    let code = date.year as i64 * 10_000
        + date.month.unwrap_or(0) as i64 * 100
        + date.day.unwrap_or(0) as i64;
    Some(BoundMeasurement {
        entity: entity.to_string(),
        property: "release".to_string(),
        value: rheo_math::exact::Exact::from_integer(code.into()),
        bound: Bound::Exact,
        date: None,
        sentence: sentence.trim().to_string(),
    })
}

/// Split a coordinated sentence into clause texts at `while`, `but`, or `;`.
/// Coordination joins two predicates with their own subjects; a comma inside a
/// phrase is not a split.
fn coordinated_clauses(sentence: &str) -> Vec<&str> {
    const SPLITS: [&str; 3] = [" while ", " but ", "; "];
    let lower = sentence.to_lowercase();
    let mut bounds = Vec::new();
    for split in SPLITS {
        let mut from = 0;
        while let Some(at) = lower[from..].find(split) {
            let at = from + at;
            bounds.push((at, at + split.len()));
            from = at + split.len();
        }
    }
    if bounds.is_empty() {
        return vec![sentence];
    }
    bounds.sort();
    let mut out = Vec::new();
    let mut start = 0;
    for (at, end) in bounds {
        // A scanner boundary may land inside a multi-byte character; a
        // defensive floor keeps the split total instead of panicking.
        let from = sentence.floor_char_boundary(start.min(sentence.len()));
        let to = sentence.floor_char_boundary(at.min(sentence.len()));
        out.push(sentence[from..to.max(from)].trim());
        start = end;
    }
    let from = sentence.floor_char_boundary(start.min(sentence.len()));
    out.push(sentence[from..].trim());
    out.into_iter()
        .filter(|clause| !clause.is_empty())
        .collect()
}

fn read_bound_measurements(
    sentence: &str,
    verbs: &BTreeSet<String>,
    wordnet: &WordNet,
    binding: Binding<'_>,
) -> Vec<BoundMeasurement> {
    let clauses = coordinated_clauses(sentence);
    if clauses.len() > 1 {
        let mut out = Vec::new();
        for clause in clauses {
            out.extend(read_bound_measurements(clause, verbs, wordnet, binding));
        }
        return out;
    }
    let words = crate::reader::tokenize(&normalize_numbers(sentence).replace('%', " percent "));

    let clause_subject = reported_object(sentence, &words, verbs, wordnet)
        .or_else(|| clause_subject(sentence, &words, verbs, wordnet, binding));
    let date = sentence_date(sentence);
    let currency = currency_indices(sentence);
    let frame = frame_target(sentence, &words, binding);
    let release = release_measurement(sentence, date, binding.topic, clause_subject.as_deref());
    let mut out = Vec::new();
    if let Some(measurement) = release {
        out.push(measurement);
    }
    for (index, word) in words.iter().enumerate() {
        let (mut value, digits) = if let Some(number) = number_word(word) {
            // A closed table: one..nineteen, tens, and `twenty-three`.
            // Thousands still come from the scale word after the number.
            (
                rheo_math::exact::Exact::from_integer(number.into()),
                number.to_string(),
            )
        } else {
            if !word.starts_with(|ch: char| ch.is_ascii_digit()) || word.contains('-') {
                continue;
            }
            if word.ends_with("st")
                || word.ends_with("nd")
                || word.ends_with("rd")
                || word.ends_with("th")
            {
                // An ordinal in a rank frame is a measurement (`placed 42nd`,
                // `the 43rd most subscribed`), not a date to skip.
                if let Some(property) = rank_frame(&words, index)
                    && let Some(entity) = clause_subject.clone()
                {
                    let digits: String =
                        word.chars().take_while(|ch| ch.is_ascii_digit()).collect();
                    if let Ok(value) = rheo_math::exact::parse(&digits) {
                        out.push(BoundMeasurement {
                            entity,
                            property,
                            value,
                            bound: bound_before(&words, index),
                            date,
                            sentence: sentence.trim().to_string(),
                        });
                    }
                }
                continue;
            }
            let raw_digits: String = word
                .chars()
                .take_while(|ch| ch.is_ascii_digit() || *ch == '.' || *ch == ',')
                .collect();
            let digits = match raw_digits.rsplit_once(',') {
                Some((_, tail)) if tail.len() != 3 => raw_digits.replacen(',', ".", 1),
                _ => raw_digits.replace(',', ""),
            };
            let Ok(value) = rheo_math::exact::parse(&digits) else {
                continue;
            };
            (value, digits)
        };
        if index > 0 && words[index - 1] == "page" {
            continue;
        }
        let mut cursor = index + 1;
        let mut scaled = false;
        if let Some(factor) = words.get(cursor).and_then(|next| scale(next)) {
            value *= rheo_math::exact::Exact::from_integer(factor.into());
            scaled = true;
            cursor += 1;
        }
        let percentage = words.get(cursor).is_some_and(|next| next == "percent");
        if percentage {
            cursor += 1;
        }
        let currency = currency.contains(&index);
        let framed = frame.as_ref().is_some_and(|frame| frame.target == index);
        let average = average_rating_property(&words, index, framed);
        let role = review_count_role(&words, index);
        let audience = audience_attribute(&words, index);
        let (entity, property) = if let Some((entity, property)) = role {
            // A review count binds to the work, not to the count phrase.
            (entity.or_else(|| clause_subject.clone()), Some(property))
        } else if let Some(property) = average {
            // `average rating of 6.3/10`: the score is the measured property,
            // not the noun after a possessive.
            let entity = match &frame {
                Some(frame) if frame.target == index => {
                    frame.entity.clone().or_else(|| clause_subject.clone())
                }
                _ => clause_subject.clone(),
            };
            (entity, Some(property))
        } else if percentage {
            // A percentage is the unit; `rating`, `score`, and `%` are one
            // measure of the same entity.
            let entity = match &frame {
                Some(frame) if frame.target == index => {
                    frame.entity.clone().or_else(|| clause_subject.clone())
                }
                _ => clause_subject.clone(),
            };
            (entity, Some("percent".to_string()))
        } else {
            match &frame {
                Some(frame) if frame.target == index => (
                    frame.entity.clone().or_else(|| clause_subject.clone()),
                    Some(frame.property.clone()),
                ),
                _ if audience.is_some() => (clause_subject.clone(), audience.clone()),
                _ if currency => (
                    clause_subject.clone(),
                    Some(currency_property(sentence, &words, index)),
                ),
                _ => (
                    clause_subject.clone(),
                    property_after(&words, cursor, wordnet),
                ),
            }
        };
        let (Some(entity), Some(property)) = (entity, property) else {
            continue;
        };
        if !scaled
            && (property.len() < 3
                || (digits.len() == 4 && (digits.starts_with("19") || digits.starts_with("20"))))
        {
            continue;
        }
        if matches!(
            property.as_str(),
            "january"
                | "february"
                | "march"
                | "april"
                | "may"
                | "june"
                | "july"
                | "august"
                | "september"
                | "october"
                | "november"
                | "december"
        ) {
            continue;
        }
        let bound = bound_before(&words, index);
        out.push(BoundMeasurement {
            entity,
            property,
            value,
            bound,
            date,
            sentence: sentence.to_string(),
        });
    }
    out
}

struct Frame {
    target: usize,
    property: String,
    entity: Option<String>,
}

/// A modifier between a possessive and its attribute noun (`biggest
/// attendance`). The noun after it is the property.
fn attribute_modifier(word: &str) -> bool {
    matches!(
        word,
        "biggest"
            | "largest"
            | "highest"
            | "lowest"
            | "smallest"
            | "greatest"
            | "best"
            | "worst"
            | "total"
            | "record"
    )
}

fn frame_target(sentence: &str, words: &[String], binding: Binding<'_>) -> Option<Frame> {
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
    let first_number = |from: usize| {
        words
            .iter()
            .enumerate()
            .skip(from)
            .find(|(_, token)| token.starts_with(|ch: char| ch.is_ascii_digit()))
            .map(|(index, _)| index)
    };
    for (index, token) in words.iter().enumerate() {
        if token != "s" || index == 0 || index + 1 >= words.len() {
            continue;
        }
        if pronoun(&words[index - 1]) || !content(&words[index - 1]) || !content(&words[index + 1])
        {
            continue;
        }
        let entity = binding.bind(core_subject(&normalize(&subject_phrase(
            sentence, words, index,
        ))));
        if entity.is_empty() || is_unresolved_pronoun(&entity) {
            continue;
        }
        let Some(target) = first_number(index + 2) else {
            continue;
        };
        // `X 's biggest attendance`: the attribute is the noun, not its
        // modifier.
        let property = (index + 1..target)
            .find(|at| content(&words[*at]) && !attribute_modifier(&words[*at]))?;
        return Some(Frame {
            target,
            property: normalize(&words[property]),
            entity: Some(entity),
        });
    }
    for (index, token) in words.iter().enumerate() {
        if !matches!(token.as_str(), "has" | "have" | "had") {
            continue;
        }
        let mut cursor = index + 1;
        if words
            .get(cursor)
            .is_some_and(|next| matches!(next.as_str(), "a" | "an" | "the"))
        {
            cursor += 1;
        }
        let Some(property) = words.get(cursor) else {
            continue;
        };
        if !words.get(cursor + 1).is_some_and(|next| next == "of") || !content(property) {
            continue;
        }
        let Some(target) = first_number(cursor + 2) else {
            continue;
        };
        return Some(Frame {
            target,
            property: normalize(property),
            entity: None,
        });
    }
    None
}

/// Adjectives between a scale and its counted noun (`24 million combined
/// sales`) do not name the property.
fn measure_modifier(word: &str) -> bool {
    word == "combined"
}

fn content_word(word: &str) -> bool {
    word.chars().all(|ch| ch.is_alphabetic()) && !crate::reader::stopword(word)
}

/// The head noun of the noun phrase after a quantity.
///
/// A quantity measures the phrase's **head**, not its first word:
/// `UEFA Champions League seasons` is one phrase whose head is `seasons`, and
/// `15,000 employees` has head `employees`. The scan takes the last noun
/// before a verb, a stopword, or four tokens. A unit (`9 seconds`) keeps its
/// established `unit tail` form.
/// The rank frame: `placed`/`ranked` before the ordinal, or `most` after it.
/// A closed cue, so `18th century` and `the 25th` stay dates.
fn rank_frame(words: &[String], index: usize) -> Option<String> {
    let previous = index
        .checked_sub(1)
        .and_then(|at| words.get(at))
        .map(String::as_str);
    if matches!(previous, Some("placed" | "ranked" | "rank" | "ranks")) {
        return Some("rank".to_string());
    }
    (words.get(index + 1).map(String::as_str) == Some("most")).then(|| "rank".to_string())
}

fn property_after(words: &[String], cursor: usize, wordnet: &WordNet) -> Option<String> {
    let unit_like = |word: &str| {
        matches!(
            word,
            "metre"
                | "meter"
                | "foot"
                | "feet"
                | "inch"
                | "mile"
                | "kilometre"
                | "kilometer"
                | "kilogram"
                | "gram"
                | "second"
                | "minute"
                | "hour"
                | "day"
                | "week"
                | "year"
                | "litre"
                | "liter"
                | "tonne"
                | "ton"
                | "pound"
                | "ounce"
                | "yard"
                | "acre"
                | "hectare"
                | "degree"
                | "celsius"
                | "fahrenheit"
        )
    };
    let mut head: Option<String> = None;
    for (offset, candidate) in words[cursor..].iter().take(4).enumerate() {
        if measure_modifier(candidate) {
            continue;
        }
        if !content_word(candidate) {
            // A stopword or punctuation ends the noun phrase.
            break;
        }
        let lemma = wordnet.lemmatize(candidate);
        // A closed abbreviation table: `45 fps`, `60 mph`.
        if matches!(candidate.as_str(), "fps" | "mph" | "kph") {
            let tail = words[cursor + offset + 1..]
                .iter()
                .find(|next| content_word(next))
                .map(String::as_str)
                .unwrap_or("");
            return Some(format!("{candidate} {tail}").trim().to_string());
        }
        if unit_like(&lemma) {
            let tail = words[cursor + offset + 1..]
                .iter()
                .find(|next| content_word(next))
                .map(String::as_str)
                .unwrap_or("");
            return Some(format!("{lemma} {tail}").trim().to_string());
        }
        if candidate.ends_with('s') && candidate.len() > 3 {
            // The head is the last plural of the phrase: `UEFA Champions
            // League seasons` measures `season`, not `UEFA`.
            head = Some(lemma);
        } else if head.is_some() || wordnet.verb_lemmas().contains(&lemma) {
            // A verb closes the phrase; adjectives before the head do not.
            break;
        }
    }
    head
}

/// `1,735,880` is one grouped number; `1,5` is a decimal comma. The word
/// splitter treats both commas as boundaries, so normalize before tokenizing.
fn normalize_numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch == ',' && index > 0 && chars[index - 1].is_ascii_digit() {
            let mut run = 0;
            while index + 1 + run < chars.len() && chars[index + 1 + run].is_ascii_digit() {
                run += 1;
            }
            let next = chars.get(index + 1 + run);
            if run == 3 && next.is_none_or(|next| !next.is_ascii_digit()) {
                // A grouped thousand separator: drop it.
            } else {
                out.push('.');
            }
            index += 1;
            continue;
        }
        out.push(ch);
        index += 1;
    }
    out
}

/// A closed table: units, tens, and one hyphenated compound (`twenty-three`).
/// `hundred`/`thousand` are scale words, not units; an unlisted spelling is
/// not a number, and no similarity is used.
fn number_word(word: &str) -> Option<i64> {
    const UNITS: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    if let Some(at) = UNITS.iter().position(|unit| *unit == word) {
        return Some(at as i64);
    }
    if let Some(at) = TENS.iter().position(|ten| *ten == word) {
        return Some(20 + 10 * at as i64);
    }
    let (tens, units) = word.rsplit_once('-')?;
    let tens = TENS.iter().position(|ten| *ten == tens)? as i64;
    let units = UNITS.iter().position(|unit| *unit == units)? as i64;
    (1..10).contains(&units).then_some(20 + 10 * tens + units)
}

/// A count of reviewers is one measure however it is worded: `<bound> N
/// critics reviewed X` and `X was reviewed by <bound> N people`. The count
/// binds to the work as `review`; `based on N critics` already binds to the
/// clause subject, so it needs no role.
///
/// Only an explicit bound on a reviewer clause is a total; a bare `N critics
/// gave` is existential and refuses.
fn review_count_role(words: &[String], index: usize) -> Option<(Option<String>, String)> {
    let reviewer = matches!(
        words.get(index + 1)?.as_str(),
        "critic"
            | "critics"
            | "review"
            | "reviews"
            | "reviewer"
            | "reviewers"
            | "people"
            | "fan"
            | "fans"
    );
    if !reviewer {
        return None;
    }
    if !matches!(
        bound_before(words, index),
        Bound::AtMost { .. } | Bound::AtLeast { .. }
    ) {
        return None;
    }
    // `N critics reviewed X`: the work is the object.
    if words.get(index + 2).map(String::as_str) == Some("reviewed") {
        let object: Vec<String> = words[index + 3..]
            .iter()
            .take_while(|word| {
                !matches!(
                    word.as_str(),
                    "on" | "in" | "at" | "for" | "by" | "during" | "and" | "with"
                )
            })
            .cloned()
            .collect();
        let entity = normalize(&canonical_subject(&object).join(" "));
        return (!entity.is_empty()).then_some((Some(entity), "review".to_string()));
    }
    // `X was reviewed by N people`: the clause subject is already the work.
    if let Some(verb) = words[..index].iter().rposition(|word| word == "reviewed")
        && words[verb + 1..index].iter().any(|word| word == "by")
    {
        return Some((None, "review".to_string()));
    }
    None
}

/// `The biggest attendance was 62,241 fans`: the attribute before the copula
/// is the property; the unit noun is not. A closed audience-unit list keeps
/// the law to counts of people at an event.
fn audience_attribute(words: &[String], index: usize) -> Option<String> {
    const UNITS: [&str; 6] = [
        "people",
        "fans",
        "spectators",
        "attendees",
        "visitors",
        "viewers",
    ];
    let glued: String = words[index]
        .chars()
        .skip_while(|ch| ch.is_ascii_digit() || *ch == '.' || *ch == ',')
        .collect();
    let next = words.get(index + 1).map(String::as_str);
    let has_unit = next.is_some_and(|unit| UNITS.contains(&unit))
        || (!glued.is_empty() && UNITS.contains(&glued.as_str()));
    if !has_unit {
        return None;
    }
    let copula = words[..index]
        .iter()
        .rposition(|word| matches!(word.as_str(), "was" | "were" | "is" | "are"))?;
    let subject = &words[..copula];
    if !subject
        .first()
        .is_some_and(|word| matches!(word.as_str(), "the" | "a" | "an"))
    {
        return None;
    }
    subject
        .iter()
        .rev()
        .find(|word| word.chars().all(|ch| ch.is_alphabetic()) && !crate::reader::stopword(word))
        .cloned()
}

fn scale(word: &str) -> Option<i64> {
    match word {
        "thousand" => Some(1_000),
        "million" => Some(1_000_000),
        "billion" => Some(1_000_000_000),
        "trillion" => Some(1_000_000_000_000),
        _ => None,
    }
}

fn bound_before(words: &[String], index: usize) -> Bound {
    let previous: Vec<&str> = words[..index]
        .iter()
        .rev()
        .take(3)
        .map(String::as_str)
        .collect();
    let has = |cue: &str| previous.contains(&cue);
    if has("under") || has("below") {
        return Bound::AtMost { strict: true };
    }
    if (has("fewer") || has("less")) && has("than") {
        return Bound::AtMost { strict: true };
    }
    if has("at") && has("most") {
        return Bound::AtMost { strict: false };
    }
    if has("up") && has("to") {
        return Bound::AtMost { strict: false };
    }
    // `averaged over 100 critics` is a phrasal verb: `over` belongs to the
    // participle, not to the count. `rated over 3.75` keeps its bound.
    let averaged_over = previous
        .iter()
        .any(|word| matches!(*word, "averaged" | "averages" | "averaging" | "average"));
    if (has("over") || has("above") || has("exceeds") || has("exceeded")) && !averaged_over {
        return Bound::AtLeast { strict: true };
    }
    if has("more") && has("than") {
        return Bound::AtLeast { strict: true };
    }
    if has("at") && has("least") {
        return Bound::AtLeast { strict: false };
    }
    if has("about") || has("around") || has("approximately") || has("roughly") {
        return Bound::Approx;
    }
    Bound::Exact
}

fn bounds_conflict(
    left: Bound,
    right: Bound,
    left_value: &rheo_math::exact::Exact,
    right_value: &rheo_math::exact::Exact,
) -> bool {
    use Bound::*;
    match (left, right) {
        (Approx, _) | (_, Approx) => false,
        (Exact, Exact) => left_value != right_value,
        (Exact, AtMost { strict }) => {
            if strict {
                left_value >= right_value
            } else {
                left_value > right_value
            }
        }
        (Exact, AtLeast { strict }) => {
            if strict {
                left_value <= right_value
            } else {
                left_value < right_value
            }
        }
        (AtMost { .. }, Exact) => bounds_conflict(right, left, right_value, left_value),
        (AtLeast { .. }, Exact) => bounds_conflict(right, left, right_value, left_value),
        (AtMost { .. }, AtMost { .. }) => false,
        (AtLeast { .. }, AtLeast { .. }) => false,
        (AtMost { strict }, AtLeast { .. }) => {
            if strict {
                left_value <= right_value
            } else {
                left_value < right_value
            }
        }
        (AtLeast { strict }, AtMost { .. }) => {
            if strict {
                right_value <= left_value
            } else {
                right_value < left_value
            }
        }
    }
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
    binding: Binding<'_>,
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
    // The condition scopes every fact this sentence yields: two claims under
    // different conditions are different assertions, and a conditional claim
    // is not the unconditional one.
    let scope = binding
        .condition
        .map(|key| format!("condition {key}"))
        .or_else(|| scope_of(sentence));
    let tokens = crate::reader::tokenize(clause);
    let year = extract_year(sentence);

    // A copular adjective is a state: `X is [not] A`.
    if let Some((subject, object, negative)) = copula_claim(sentence) {
        // `No A is B` is `every A is not B`: the determiner carries the
        // negation, and the quantifier stays universal, so it pairs with
        // `Every A is B`.
        let (subject, negative, universal_negative) = match leading_no(&subject) {
            Some(rest) => (rest.to_string(), true, true),
            None => (subject, negative, false),
        };
        // The quantifier is the sentence's, read before normalization drops it.
        let declared_quantifier = quantifier_of(&subject);
        let subject = strip_universal(&subject);
        let subject = match roster {
            Some(roster) => roster
                .canonical(&subject)
                .unwrap_or_else(|| normalize(&subject)),
            None => normalize(&subject),
        };
        let subject = binding.bind(core_subject(&subject));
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
            let measurement = parse_measurement(object);
            let quantifier = if universal_negative {
                Some("every".to_string())
            } else {
                declared_quantifier.clone()
            };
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
            scope: scope.clone(),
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
    let Some((index, verb)) = main_verb(sentence, &tokens, verbs, wordnet) else {
        return;
    };
    if std::env::var("RHEO_DEBUG_CONSISTENCY").is_ok() {
        eprintln!("SENT {sentence:?}\nTOKENS {tokens:?}\nVERB index={index} {verb:?}");
    }
    let subject = binding.bind(core_subject(&normalize(&subject_phrase(
        clause, &tokens, index,
    ))));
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
                scope: scope.clone(),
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
                scope: scope.clone(),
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
                scope: scope.clone(),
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
            scope: scope.clone(),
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
            scope: scope.clone(),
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
/// The clause after a fronted adjunct: a participial or prepositional opener,
/// a comma, and a verb before the next comma. Returns the text after the
/// comma, or `None` when the comma is an appositive boundary.
fn fronted_clause<'a>(
    sentence: &'a str,
    verbs: &BTreeSet<String>,
    wordnet: &WordNet,
) -> Option<&'a str> {
    let opener = crate::reader::tokenize(sentence).into_iter().next()?;
    let lemma = wordnet.inflected_lemma(&opener);
    let participial = verbs.contains(&opener)
        || wordnet.verb_lemmas().contains(&lemma)
        || opener.ends_with("ed")
        || opener.ends_with("ing");
    if !participial {
        return None;
    }
    let at = sentence.find(',')?;
    let tail = sentence[at + 1..].trim_start();
    let next_comma = tail.find(',').unwrap_or(tail.len());
    let has_verb = crate::reader::tokenize(&tail[..next_comma])
        .iter()
        .any(|word| {
            if auxiliary(word) {
                return false;
            }
            let lemma = wordnet.inflected_lemma(word);
            verbs.contains(word) || (lemma != *word && wordnet.verb_lemmas().contains(&lemma))
        });
    has_verb.then_some(tail)
}

fn main_verb<'a>(
    sentence: &str,
    tokens: &'a [String],
    verbs: &BTreeSet<String>,
    wordnet: &WordNet,
) -> Option<(usize, &'a String)> {
    main_verb_from(sentence, tokens, verbs, wordnet, 0)
}

/// A temporal fronted PP ends at its comma: `In its opening weekend , …`,
/// `By August 2015 , …`. The main verb cannot be inside the phrase; the clause
/// runs from the token after the comma.
fn temporal_fronted_end(sentence: &str, tokens: &[String]) -> Option<usize> {
    let opener = tokens.first()?;
    if !matches!(
        opener.as_str(),
        "in" | "on" | "during" | "after" | "before" | "since" | "by"
    ) {
        return None;
    }
    // Punctuation is not a token: map the comma back to the token list.
    let end = comma_positions(sentence)
        .into_iter()
        .find(|position| *position > 0 && *position < 8)?;
    let temporal = tokens[..end.min(tokens.len())].iter().any(|token| {
        matches!(
            token.as_str(),
            "day"
                | "days"
                | "week"
                | "weeks"
                | "weekend"
                | "weekends"
                | "month"
                | "months"
                | "year"
                | "years"
                | "season"
                | "seasons"
                | "quarter"
                | "quarters"
                | "decade"
                | "decades"
        ) || (token.len() == 4 && token.chars().all(|ch| ch.is_ascii_digit()))
    });
    temporal.then_some(end)
}

fn main_verb_from<'a>(
    sentence: &str,
    tokens: &'a [String],
    verbs: &BTreeSet<String>,
    wordnet: &WordNet,
    from: usize,
) -> Option<(usize, &'a String)> {
    let passive = tokens.iter().any(|token| token == "by");
    let raw = crate::reader::split_words(sentence);
    for (index, token) in tokens.iter().enumerate() {
        if index < from {
            continue;
        }
        let lemma = wordnet.inflected_lemma(token);
        let known =
            verbs.contains(token) || (lemma != *token && wordnet.verb_lemmas().contains(&lemma));
        if !known || auxiliary(token) {
            continue;
        }
        // `projected to gross $12 million`: a verb after `to` is an infinitive,
        // not the finite clause verb.
        if index > 0 && tokens[index - 1] == "to" {
            continue;
        }
        // `By 23 March 2014, the album sold`: a month beside a number is a
        // date, not the verb `march`.
        let adjacent_number = |candidate: Option<&String>| {
            candidate.is_some_and(|next| next.chars().all(|ch| ch.is_ascii_digit()))
        };
        if month_name(token)
            && (adjacent_number(tokens.get(index + 1))
                || (index > 0 && adjacent_number(tokens.get(index - 1))))
        {
            continue;
        }
        // The subject precedes the verb; a verb-form token with no subject is a
        // proper noun that is also a verb lemma (`Bob`).
        if base_subject_phrase(&tokens[..index]).is_empty() {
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
            // A noun inside a proper name (`YouTube channel Chuchu TV`,
            // `Sports City 's`) is not the clause verb when a finite verb
            // follows: the name's interior is not the predicate.
            let in_name = raw
                .get(index + 1)
                .is_some_and(|word| word.chars().next().is_some_and(char::is_uppercase))
                && raw.get(index + 2).is_some_and(|word| {
                    word.chars().next().is_some_and(char::is_uppercase)
                        || word == "s"
                        || word == "'s"
                });
            let later_finite = tokens[index + 1..]
                .iter()
                .any(|later| is_copula(later) || (verbs.contains(later) && !auxiliary(later)));
            if finite || preposition || (in_name && later_finite) {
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

fn month_name(token: &str) -> bool {
    matches!(
        token,
        "january"
            | "february"
            | "march"
            | "april"
            | "may"
            | "june"
            | "july"
            | "august"
            | "september"
            | "october"
            | "november"
            | "december"
    )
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
    let profile = std::env::var_os("RHEO_PROFILE").is_some();
    let lap = std::time::Instant::now();
    let pairs = polarity_pairs(facts, wordnet, groups, functional);
    if profile {
        eprintln!("      analyze polarity: {} ms", lap.elapsed().as_millis());
    }
    let lap = std::time::Instant::now();
    let temporal = requirement_conflicts(facts, events, wordnet);
    if profile {
        eprintln!("      analyze temporal: {} ms", lap.elapsed().as_millis());
    }
    let lap = std::time::Instant::now();
    let contrasts = narrative_contrasts(relations);
    if profile {
        eprintln!("      analyze contrasts: {} ms", lap.elapsed().as_millis());
    }
    (pairs, temporal, contrasts)
}

/// Distribute a plural copular subject: `video or audio elements` asserts of
/// `video elements` and `audio elements` when the right conjunct carries a
/// head noun. A single-word right side (`cats and dogs`) is left whole, and a
/// multi-word left side is not guessed.
/// An appositive or exemplar clause is not part of the subject head:
/// `pacus, South American fish …` -> `pacus`; `fossil fuels such as …` ->
/// `fossil fuels`.
/// The class a universal quantifier names: `every response` -> `response`.
/// Only the copula branch strips it, because that branch records the
/// quantifier as its own field.
fn strip_universal(subject: &str) -> String {
    for cue in ["every ", "all ", "Every ", "All "] {
        if let Some(rest) = subject.strip_prefix(cue) {
            return rest.trim().to_string();
        }
    }
    subject.to_string()
}

/// The noun phrase after a leading `no`, or `None`.
fn leading_no(subject: &str) -> Option<&str> {
    let rest = subject
        .strip_prefix("no ")
        .or_else(|| subject.strip_prefix("No "))?;
    (!rest.trim().is_empty()).then_some(rest.trim())
}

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

pub(crate) fn is_quantifier(word: &str) -> bool {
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
/// `this code`, `this example`, `the program`: a page-local referent, not a
/// document-wide subject. Two different examples may compile and not compile.
fn deictic_sentence(sentence: &str) -> bool {
    let sentence = sentence.to_lowercase();
    [
        "this code",
        "this example",
        "this program",
        "this snippet",
        "the code",
        "the example",
        "the program",
    ]
    .iter()
    .any(|cue| sentence.contains(cue))
}

/// A subject that ends in a function word (`own the`) is a parse fragment,
/// not a term; it cannot carry a contradiction.
fn malformed_subject(subject: &str) -> bool {
    subject
        .split_whitespace()
        .last()
        .is_none_or(|word| crate::closure::is_determiner(word) || crate::reader::stopword(word))
}

fn deictic_subject(subject: &str) -> bool {
    matches!(
        subject.split_whitespace().next(),
        Some("this" | "that" | "these" | "those" | "you" | "we" | "i")
    )
}

/// State identity up to a verb or object synonym: `drain concrete` and
/// `discharge concrete` are one claim; `fly` and `fly` agree.
/// `never ... without ...` / `not ... without ...` states a necessary
/// condition, not a denial of the predicate. `A clause is never asserted
/// without a span` does not contradict `The clause is ... span`.
fn is_necessary_condition(sentence: &str) -> bool {
    let sentence = sentence.to_lowercase();
    (sentence.contains("never") || sentence.contains("not")) && sentence.contains("without")
}

/// A quotation with an attribution is reported speech: the speaker asserted it,
/// the document did not. It is not a truth-apt state.
fn is_quoted_speech(sentence: &str) -> bool {
    let sentence = sentence.trim();
    let quoted =
        sentence.starts_with('"') || sentence.starts_with('“') || sentence.contains(": \"");
    quoted
        && [
            " said",
            " asked",
            " replied",
            " answered",
            " shouted",
            " whispered",
        ]
        .iter()
        .any(|cue| sentence.contains(cue))
}

/// A speech act is evidence of what someone said, not a truth-apt state. Two
/// dialogue lines by one speaker are not a contradiction.
fn is_speech_state(state: &str) -> bool {
    matches!(
        state.split_whitespace().next().unwrap_or(""),
        "say"
            | "said"
            | "ask"
            | "asked"
            | "reply"
            | "replied"
            | "answer"
            | "answered"
            | "tell"
            | "told"
            | "whisper"
            | "whispered"
            | "shout"
            | "shouted"
            | "write"
            | "wrote"
            | "report"
            | "reported"
            | "claim"
            | "claimed"
            | "assert"
            | "asserted"
            | "state"
            | "stated"
    )
}

/// A past-tense action is an event, not a state. With no year, two pages may
/// be two moments in a narrative; the pair is a revision candidate, not a
/// proven contradiction.
fn is_event_state(state: &str) -> bool {
    let first = state.split_whitespace().next().unwrap_or("");
    if first.ends_with("ed") {
        return true;
    }
    matches!(
        first,
        "went"
            | "came"
            | "saw"
            | "took"
            | "made"
            | "gave"
            | "found"
            | "left"
            | "ran"
            | "rose"
            | "fell"
            | "began"
            | "became"
            | "brought"
            | "thought"
            | "heard"
            | "felt"
            | "kept"
            | "held"
            | "met"
            | "sent"
            | "built"
            | "spent"
            | "stood"
            | "understood"
            | "won"
            | "lost"
    )
}

fn states_agree(wordnet: &WordNet, left: &str, right: &str) -> bool {
    // An empty state is not a predicate. Two sentences that both deny an
    // unparsed predicate (`we need not ...` / `we have not ...`) do not
    // contradict each other.
    if left.is_empty() || right.is_empty() {
        return false;
    }
    if left == right {
        return true;
    }
    let (left_verb, left_object) = left.split_once(' ').unwrap_or((left, ""));
    let (right_verb, right_object) = right.split_once(' ').unwrap_or((right, ""));
    let verb = left_verb == right_verb
        || wordnet.synonyms(left_verb).contains(right_verb)
        || wordnet.synonyms(right_verb).contains(left_verb);
    // One empty object and one non-empty object are different states, not a
    // contradiction: `applied` is not `give ontological`.
    let object = left_object == right_object
        || (!left_object.is_empty()
            && !right_object.is_empty()
            && (wordnet.synonyms(left_object).contains(right_object)
                || wordnet.synonyms(right_object).contains(left_object)));
    verb && object
}

/// Two facts conflict when they attribute incompatible states over the same
/// interval: an explicit negation, or two complementary antonymous states.
/// A fact with a year is valid at that year; a fact without one is valid
/// throughout. Disjoint years are a state change, not a contradiction. Duplicate
/// readings of one sentence (copula and projection) collapse to one pair.
fn polarity_pairs(
    all_facts: &[Fact],
    wordnet: &WordNet,
    groups: &[crate::exclusive::ExclusiveGroup],
    functional: &std::collections::BTreeSet<String>,
) -> Vec<Inconsistency> {
    // A repeated sentence yields the same fact on every occurrence; comparing
    // every copy is quadratic and can never add a new pair because the output
    // keys are already deduplicated. Keep the first occurrence of each fact.
    let mut seen = BTreeSet::new();
    let mut facts: Vec<&Fact> = Vec::new();
    for fact in all_facts {
        let measurement = fact.measurement.as_ref().map(|measurement| {
            (
                rheo_math::exact::format_exact(&measurement.value),
                measurement.unit.clone(),
                measurement.property.clone(),
            )
        });
        let key = (
            fact.subject.clone(),
            fact.state.clone(),
            fact.polarity,
            fact.year,
            fact.scope.clone(),
            fact.quantifier.clone(),
            fact.class_scope.clone(),
            measurement,
        );
        if seen.insert(key) {
            facts.push(fact);
        }
    }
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
    let profile = std::env::var_os("RHEO_PROFILE").is_some();
    let lap = std::time::Instant::now();
    let mut pairs = Vec::new();
    for (positives, negatives) in by_subject.values() {
        let found = positives.iter().find_map(|&left| {
            negatives.iter().find_map(|&right| {
                let (affirmed, denied) = (&facts[left], &facts[right]);
                (affirmed.sentence != denied.sentence
                    && overlap(affirmed.year, denied.year)
                    && same_scope(affirmed.scope.as_deref(), denied.scope.as_deref())
                    && same_option(&affirmed.quantifier, &denied.quantifier)
                    && same_option(&affirmed.class_scope, &denied.class_scope)
                    && states_agree(wordnet, &affirmed.state, &denied.state)
                    && (!deictic_subject(&affirmed.subject)
                        && !deictic_subject(&denied.subject)
                        && !deictic_sentence(&affirmed.sentence)
                        && !deictic_sentence(&denied.sentence)
                        || affirmed.page == denied.page))
                    .then_some((left, right))
            })
        });
        let Some((left, right)) = found else { continue };
        let (affirmed, denied) = (&facts[left], &facts[right]);
        if is_speech_state(&affirmed.state)
            || is_speech_state(&denied.state)
            || is_quoted_speech(&affirmed.sentence)
            || is_quoted_speech(&denied.sentence)
            || is_necessary_condition(&affirmed.sentence)
            || is_necessary_condition(&denied.sentence)
            || crate::prose_filters::is_code_like(&affirmed.sentence)
            || crate::prose_filters::is_code_like(&denied.sentence)
        {
            continue;
        }
        if malformed_subject(&affirmed.subject) || malformed_subject(&denied.subject) {
            continue;
        }
        let revision = affirmed.page != denied.page
            && affirmed.year.is_none()
            && denied.year.is_none()
            && (is_event_state(&affirmed.state) || is_event_state(&denied.state));
        pairs.push(Inconsistency {
            positive: evidence(affirmed.page, &affirmed.sentence),
            negative: evidence(denied.page, &denied.sentence),
            revision,
        });
    }
    if profile {
        eprintln!("      polarity subject: {} ms", lap.elapsed().as_millis());
    }
    let lap = std::time::Instant::now();
    // A contradiction needs two claims. One sentence that yields both a
    // positive and a negative fact (a `no` subject and an affirmative clause)
    // is not evidence against itself; the report would quote one span twice.

    // Two affirmative states of one subject that are complementary antonyms
    // conflict over the same interval; contrary antonyms do not. `same_entity`
    // requires the same first token and at least two tokens, so group the
    // affirmative facts by that token: a pair across groups cannot match.
    let mut by_first: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, fact) in facts.iter().enumerate() {
        if !fact.polarity {
            continue;
        }
        let first = first_token(&fact.subject).to_ascii_lowercase();
        if first.is_empty() {
            continue;
        }
        by_first.entry(first).or_default().push(index);
    }
    let mut candidates: Vec<(usize, usize)> = Vec::new();
    for group in by_first.values() {
        for left in 0..group.len() {
            for right in left + 1..group.len() {
                candidates.push((group[left], group[right]));
            }
        }
    }
    candidates.sort_unstable();
    let mut emitted: BTreeSet<(&str, &str, &str)> = BTreeSet::new();
    for &(left, right) in &candidates {
        let (affirmed, denied) = (&facts[left], &facts[right]);
        if !affirmed.polarity
            || !denied.polarity
            || !same_entity(&affirmed.subject, &denied.subject)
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
                revision: false,
            });
        }
    }
    if profile {
        eprintln!(
            "      polarity complementary: {} ms",
            lap.elapsed().as_millis()
        );
    }
    let lap = std::time::Instant::now();
    // A definite functional relation has one value: `the capital of
    // Australia` cannot be both Sydney and Canberra. Complementary/group
    // states were already emitted above; measurements have their own law.
    let mut relations: BTreeSet<(String, String, String)> = BTreeSet::new();
    let mut by_subject_all: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, fact) in facts.iter().enumerate() {
        by_subject_all
            .entry(fact.subject.as_str())
            .or_default()
            .push(index);
    }
    let mut functional_candidates = Vec::new();
    for group in by_subject_all.values() {
        for left in 0..group.len() {
            for right in left + 1..group.len() {
                functional_candidates.push((group[left], group[right]));
            }
        }
    }
    functional_candidates.sort_unstable();
    for &(left, right) in &functional_candidates {
            let (first, second) = (facts[left], facts[right]);
            if !first.polarity
                || !second.polarity
                || first.subject != second.subject
                || first.state == second.state
                || !functions::functional_subject(&first.subject, functional)
                // Two positive values without a shared instant are a change in
                // a status log and a contradiction in two sources; the law
                // cannot tell them apart, so it pairs and the report names the
                // limit (see the log, 2026-12-01).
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
                    revision: true,
                });
            }
    }

    if profile {
        eprintln!(
            "      polarity functional: {} ms",
            lap.elapsed().as_millis()
        );
    }
    let lap = std::time::Instant::now();
    // Two positive measurements of one subject, in the same unit and of the
    // same property, cannot hold different values.
    let mut measured: BTreeSet<(String, String, String, String, String)> = BTreeSet::new();
    let mut measured_groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, fact) in facts.iter().enumerate() {
        if fact.polarity && fact.measurement.is_some() {
            measured_groups
                .entry(fact.subject.as_str())
                .or_default()
                .push(index);
        }
    }
    let mut measured_candidates = Vec::new();
    for group in measured_groups.values() {
        for left in 0..group.len() {
            for right in left + 1..group.len() {
                measured_candidates.push((group[left], group[right]));
            }
        }
    }
    measured_candidates.sort_unstable();
    for &(left, right) in &measured_candidates {
            let (first, second) = (facts[left], facts[right]);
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
                // Two values of one property, with no instant named: the later
                // entry may revise the earlier (a status log, a growing count).
                pairs.push(Inconsistency {
                    positive: evidence(first.page, &first.sentence),
                    negative: evidence(second.page, &second.sentence),
                    revision: true,
                });
            }
    }
    if profile {
        eprintln!(
            "      polarity measurements: {} ms",
            lap.elapsed().as_millis()
        );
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
    let sentence = copula_clause(sentence);
    let tokens = crate::reader::tokenize(sentence);
    let copula = tokens
        .iter()
        .position(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))?;
    let next = tokens.get(copula + 1)?;
    let negative = matches!(next.as_str(), "not" | "never");
    let object_start = if negative { copula + 2 } else { copula + 1 };
    let (start, end) = subject_bounds(sentence, &tokens, copula);
    let subject = tokens[start..end].join(" ");
    let object = tokens.get(object_start..)?.join(" ");
    if subject.trim().is_empty() || object.trim().is_empty() {
        return None;
    }
    Some((subject, object, negative))
}

/// A copula's object is its own clause. A depth-zero `;` always ends it, and a
/// depth-zero `,` ends it when an independent clause follows (a copula in the
/// remainder). A list (`a tool, a language, and a library`) has no clause, so
/// it stays whole; the negation of the head never reaches a later conjunct.
fn copula_clause(sentence: &str) -> &str {
    let Some(head) = first_copula_at(sentence) else {
        return sentence;
    };
    let mut depth = 0i32;
    let mut fence = false;
    for (at, ch) in sentence.char_indices() {
        match ch {
            '`' => fence = !fence,
            '(' | '[' | '{' if !fence => depth += 1,
            ')' | ']' | '}' if !fence => depth -= 1,
            ';' if depth == 0 && !fence && at > head => return &sentence[..at],
            ',' if depth == 0 && !fence && at > head => {
                let rest = crate::reader::tokenize(&sentence[at + 1..]);
                if rest
                    .iter()
                    .any(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))
                {
                    return &sentence[..at];
                }
            }
            _ => {}
        }
    }
    sentence
}

/// The byte offset of the sentence's first `is`/`are`/`was`/`were` word.
fn first_copula_at(sentence: &str) -> Option<usize> {
    let mut start = 0;
    for word in sentence.split_whitespace() {
        let at = start + sentence[start..].find(word)?;
        let bare = word.trim_matches(|ch: char| !ch.is_alphabetic());
        if matches!(bare, "is" | "are" | "was" | "were") {
            return Some(at);
        }
        start = at + word.len();
    }
    None
}

fn extract_year(text: &str) -> Option<u32> {
    let years: BTreeSet<u32> = crate::reader::tokenize(text)
        .into_iter()
        .filter_map(|token| {
            let digits: String = token.chars().filter(char::is_ascii_digit).collect();
            let year: u32 = digits.parse().ok()?;
            (1900..=2099).contains(&year).then_some(year)
        })
        .collect();
    // A sentence that states two years states a range (`1998-99 and 2014-15`);
    // its year is not one event's date.
    (years.len() == 1).then(|| *years.first().unwrap())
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

/// A subject is the noun phrase that governs the claim: a fronted
/// prepositional phrase is an adjunct, a trailing one is not part of the
/// subject, and a possessive `'s` is a marker rather than a word.
fn canonical_subject(tokens: &[String]) -> Vec<String> {
    let (start, end) = canonical_subject_span(tokens);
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

fn canonical_subject_span(tokens: &[String]) -> (usize, usize) {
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
        // A trailing preposition needs a complement to be an adjunct; in
        // `the night before has` it is the last word of the name.
        if index + 1 < tokens.len()
            && adjunct_preposition(token)
            && token != "of"
            && tokens.get(index + 1).is_some_and(|next| next != "s")
        {
            end = index;
            break;
        }
    }
    (start, end)
}

/// Adverbs and participles that open a comma-terminated adjunct
/// (`Furthermore, the video …`, `Averaged over 100 critics, the film …`).
fn fronted_marker(token: &str) -> bool {
    matches!(
        token,
        "furthermore"
            | "moreover"
            | "however"
            | "additionally"
            | "meanwhile"
            | "subsequently"
            | "later"
            | "then"
            | "thus"
            | "therefore"
            | "consequently"
            | "finally"
            | "next"
            | "averaged"
            | "compared"
            | "following"
            | "given"
            | "regarding"
            | "considering"
    )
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

fn subject_span(
    sentence: &str,
    tokens: &[String],
    verbs: &BTreeSet<String>,
    wordnet: &WordNet,
) -> Option<(usize, usize)> {
    let index = main_verb(sentence, tokens, verbs, wordnet)
        .map(|(index, _)| index)
        .or_else(|| {
            tokens
                .iter()
                .position(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))
        })?;
    // A fronted adjunct ends at its comma, so the topic is the main clause
    // subject (`On Rotten Tomatoes, it holds …` -> `it` -> the topic).
    let (start, end) = subject_bounds(sentence, tokens, index);
    (start < end).then_some((start, end))
}

/// The entity a definite description names: `the film` → `film`, `the film 's
/// rating` → `film`. A proper-named subject is not a description.
fn descriptive_subject(
    sentence: &str,
    verbs: &BTreeSet<String>,
    wordnet: &WordNet,
) -> Option<String> {
    let tokens = crate::reader::tokenize(sentence);
    let raw = crate::reader::split_words(sentence);
    let (start, end) = structural_span(sentence, &tokens, verbs, wordnet)?;
    if end > raw.len() {
        return None;
    }
    let named = raw[start..end].iter().enumerate().any(|(offset, word)| {
        start + offset > 0 && word.chars().next().is_some_and(char::is_uppercase)
    });
    if named {
        return None;
    }
    let definite = raw
        .get(start)
        .is_some_and(|word| word.eq_ignore_ascii_case("the"))
        || (start > 0 && raw[start - 1].eq_ignore_ascii_case("the"));
    if !definite {
        return None;
    }
    let lower = &tokens[start..end];
    for (offset, token) in lower.iter().enumerate() {
        if token == "s" && offset > 0 && offset + 1 < lower.len() {
            return Some(normalize(&lower[..offset].join(" ")));
        }
    }
    Some(normalize(&lower.join(" ")))
}

/// The document's topic: its unique proper-named subject. A description binds
/// to it only when no rival name exists.
fn structural_span(
    sentence: &str,
    tokens: &[String],
    verbs: &BTreeSet<String>,
    wordnet: &WordNet,
) -> Option<(usize, usize)> {
    let index = main_verb(sentence, tokens, verbs, wordnet)
        .map(|(index, _)| index)
        .or_else(|| {
            tokens
                .iter()
                .position(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))
        })?;
    let index = finite_index(tokens, index);
    let (start, end) = subject_bounds(sentence, tokens, index);
    (start < end).then_some((start, end))
}

/// The finite verb precedes its complement. A verb candidate after a copula
/// and a number (`The attendance was 62,241 fans`) is a noun in the
/// predicate, so the copula is the clause boundary.
fn finite_index(tokens: &[String], index: usize) -> usize {
    match tokens
        .iter()
        .position(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))
    {
        Some(copula)
            if index > copula
                && tokens[copula..index]
                    .iter()
                    .any(|token| token.starts_with(|ch: char| ch.is_ascii_digit())) =>
        {
            copula
        }
        _ => index,
    }
}

fn document_topic(
    document: &str,
    scope: &Scope,
    verbs: &BTreeSet<String>,
    wordnet: &WordNet,
) -> Option<String> {
    let mut names = BTreeSet::new();
    let mut descriptions = BTreeSet::new();
    let mut titles = BTreeSet::new();
    for page in crate::reader::pages(document) {
        if page.number < scope.start || page.number > scope.end {
            continue;
        }
        for sentence in crate::reader::sentences(&page.text) {
            // A heading is a section label, not a claim: it names no subject
            // the prose refers back to. Read as a sentence it donates its
            // label as the document topic, and a later definite description
            // then binds to the label instead of its own noun
            // (`# Gate` + `The suite is not the scan` -> `gate`).
            if sentence.trim_start().starts_with('#') {
                continue;
            }
            let tokens = crate::reader::tokenize(&sentence);
            let raw = crate::reader::split_words(&sentence);
            let Some((start, mut end)) = subject_span(&sentence, &tokens, verbs, wordnet) else {
                continue;
            };
            if end > raw.len() {
                continue;
            }
            let named = raw[start..end].iter().enumerate().any(|(offset, word)| {
                start + offset > 0 && word.chars().next().is_some_and(char::is_uppercase)
            });
            // A possessive owner continues a capitalized name:
            // `King Abdullah | Sports City 's`.
            if let Some(possessive) = tokens.iter().position(|token| token == "s")
                && possessive > end
                && raw[end..possessive].iter().all(|word| {
                    !word.is_empty() && word.chars().next().is_some_and(char::is_uppercase)
                })
            {
                end = possessive;
            }
            let slice = &tokens[start..end];
            let possessive = slice
                .iter()
                .enumerate()
                .position(|(offset, token)| token == "s" && offset > 0 && offset + 1 < slice.len());
            let subject = match possessive {
                Some(at) => normalize(&slice[..at].join(" ")),
                None => normalize(&slice.join(" ")),
            };
            if subject.is_empty() || is_unresolved_pronoun(&subject) {
                continue;
            }
            // A sentence-initial capitalized subject with no determiner
            // (`Blended was rated …`) is the discourse title a later pronoun
            // can bind to.
            if let Some(word) = raw.get(start)
                && raw.len() > 1
            {
                let lower = word.to_lowercase();
                let finite_after = tokens
                    .iter()
                    .skip(start + 1)
                    .any(|token| crate::closure::is_auxiliary(token));
                let looks_like_verb = verbs.contains(&lower)
                    || (wordnet.inflected_lemma(&lower) != lower
                        && wordnet.verb_lemmas().contains(&wordnet.inflected_lemma(&lower)));
                if word.chars().all(|ch| ch.is_alphabetic())
                    && word.chars().next().is_some_and(char::is_uppercase)
                    && !crate::closure::is_determiner(&lower)
                    && !crate::reader::stopword(&lower)
                    && !is_quantifier(&lower)
                    && !adjunct_preposition(&lower)
                    && !fronted_marker(&lower)
                    && number_word(&lower).is_none()
                    && (!looks_like_verb || finite_after)
                    && !matches!(
                        lower.as_str(),
                        "less"
                            | "more"
                            | "fewer"
                            | "based"
                            | "about"
                            | "around"
                            | "nearly"
                            | "almost"
                    )
                {
                    titles.insert(normalize(word));
                }
            }
            if named {
                names.insert(entity_name(&sentence, start, end).unwrap_or(subject));
            } else if let Some(description) = descriptive_subject(&sentence, verbs, wordnet)
                && !clause_like(&description)
            {
                // The description's span is the predicate's own: re-deriving
                // the string from a different span produced `suite is not the
                // 54` for `the suite`, and a later bind adopted it as the
                // subject.
                descriptions.insert(description);
            }
        }
    }
    if names.len() == 1 {
        return names.into_iter().next();
    }
    if titles.len() == 1 {
        return titles.into_iter().next();
    }
    // A work named only in object position (`reviewed The Night Before`) is
    // still the topic; a source (`On Rotten Tomatoes`) is not.
    let objects = object_names(document, scope);
    if objects.len() == 1 {
        return objects.into_iter().next();
    }
    if descriptions.len() == 1 {
        return descriptions.into_iter().next();
    }
    None
}

/// Proper-name runs outside source or person-introducing positions. `the`/`a`
/// are stripped before the check so `The Night Before` is a name.
fn object_names(document: &str, scope: &Scope) -> BTreeSet<String> {
    const EXCLUDE: [&str; 18] = [
        "by",
        "from",
        "on",
        "in",
        "at",
        "via",
        "according",
        "to",
        "stars",
        "starring",
        "directed",
        "written",
        "produced",
        "featuring",
        "under",
        "over",
        "less",
        "more",
    ];
    let mut out = BTreeSet::new();
    for page in crate::reader::pages(document) {
        if page.number < scope.start || page.number > scope.end {
            continue;
        }
        for sentence in crate::reader::sentences(&page.text) {
            // A heading is a label: the words in it name a section, not an
            // entity the prose mentions.
            if sentence.trim_start().starts_with('#') {
                continue;
            }
            let raw = crate::reader::split_words(&sentence);
            let mut index = 0;
            while index < raw.len() {
                let capitalized = raw[index].chars().next().is_some_and(char::is_uppercase);
                if !capitalized {
                    index += 1;
                    continue;
                }
                let start = index;
                while index < raw.len() && raw[index].chars().next().is_some_and(char::is_uppercase)
                {
                    index += 1;
                }
                if start == 0 {
                    // Sentence-initial capitalization is not a proper-name cue:
                    // `Hello.` is not a title that later descriptions bind to.
                    continue;
                }
                let mut run = &raw[start..index];
                if run.len() > 1 && matches!(run[0].to_lowercase().as_str(), "the" | "a" | "an") {
                    run = &run[1..];
                }
                let first = run[0].to_lowercase();
                let previous = start
                    .checked_sub(1)
                    .and_then(|at| raw.get(at))
                    .map(|word| word.to_lowercase())
                    .unwrap_or_default();
                if !EXCLUDE.contains(&previous.as_str())
                    && !crate::reader::stopword(&first)
                    && !month_name(&first)
                    && number_word(&first).is_none()
                    && !is_quantifier(&first)
                {
                    out.insert(normalize(&run.join(" ")));
                }
            }
        }
    }
    out
}

/// How a definite description in one sentence binds to the document's topic,
/// and the condition a leading `When/If C, S` clause scopes its claim to.
#[derive(Debug, Clone, Copy, Default)]
struct Binding<'a> {
    description: Option<&'a str>,
    topic: Option<&'a str>,
    condition: Option<&'a str>,
}

impl Binding<'_> {
    fn bind(self, subject: String) -> String {
        match (self.description, self.topic) {
            (Some(description), Some(topic)) if subject == normalize(description) => {
                topic.to_string()
            }
            _ => subject,
        }
    }
}

fn base_subject_phrase(tokens: &[String]) -> String {
    let tokens = canonical_subject(tokens);
    let start = 0;
    let mut end = tokens.len();
    strip_subject(&tokens, start, &mut end)
}

fn subject_phrase(sentence: &str, tokens: &[String], verb_index: usize) -> String {
    let (start, mut end) = subject_bounds(sentence, tokens, verb_index);
    strip_subject(tokens, start, &mut end)
}

fn strip_subject(tokens: &[String], mut start: usize, end: &mut usize) -> String {
    while start < *end
        && !is_quantifier(&tokens[start])
        && (crate::reader::stopword(&tokens[start])
            || crate::closure::is_determiner(&tokens[start])
            || is_negator(&tokens[start]))
    {
        start += 1;
    }
    while *end > start
        && (crate::closure::is_auxiliary(&tokens[*end - 1]) || is_negator(&tokens[*end - 1]))
    {
        *end -= 1;
    }
    tokens[start..*end].join(" ")
}

/// The subject runs from the last comma before the verb when the clause opens
/// with an adjunct (`According to X, Y has …`); otherwise the base span holds.
fn base_subject_bounds(tokens: &[String], verb_index: usize) -> (usize, usize) {
    let (start, mut end) = canonical_subject_span(&tokens[..verb_index]);
    while end > start && crate::closure::is_auxiliary(&tokens[end - 1]) {
        end -= 1;
    }
    (start, end)
}

fn subject_bounds(sentence: &str, tokens: &[String], verb_index: usize) -> (usize, usize) {
    let (mut start, mut end) = base_subject_bounds(tokens, verb_index);
    if let Some(comma) = comma_start(sentence, tokens, verb_index) {
        start = comma;
        end = verb_index;
        while end > start && crate::closure::is_auxiliary(&tokens[end - 1]) {
            end -= 1;
        }
    }
    (start, end)
}

fn comma_start(sentence: &str, tokens: &[String], verb_index: usize) -> Option<usize> {
    let attribution = tokens.first().is_some_and(|token| token == "according")
        && tokens.get(1).is_some_and(|token| token == "to");
    let basis = tokens.first().is_some_and(|token| token == "based")
        && tokens.get(1).is_some_and(|token| token == "on");
    let fronted = tokens
        .first()
        .is_some_and(|token| adjunct_preposition(token) || fronted_marker(token));
    if !attribution && !basis && !fronted {
        return None;
    }
    // The fronted PP ends at the last comma before the verb: earlier commas
    // belong to a date (`March 23, 2014`), a list, or an internal phrase.
    comma_positions(sentence)
        .into_iter()
        .rfind(|position| *position > 0 && *position < verb_index)
}

fn comma_positions(sentence: &str) -> Vec<usize> {
    let mut words = 0usize;
    let mut positions = Vec::new();
    for segment in sentence.split_word_bounds() {
        if segment.contains(',') {
            positions.push(words);
        } else if segment.chars().any(|ch| ch.is_alphanumeric()) {
            words += 1;
        }
    }
    positions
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

    #[test]
    fn a_noun_before_of_names_the_currency_quantity() {
        let view = |text: &str| crate::reader::tokenize(&normalize_numbers(text));
        let w =
            view("for a worldwide total of $ 26.3 million , against a budget of $ 25 million .");
        let at = w.iter().position(|token| token == "26.3").expect("total");
        assert_eq!(currency_property("", &w, at), "total");
        let at = w.iter().position(|token| token == "25").expect("budget");
        assert_eq!(currency_property("", &w, at), "budget");
    }

    #[test]
    fn a_location_adjunct_keeps_its_preposition() {
        let view = |text: &str| crate::reader::tokenize(&normalize_numbers(text));
        let w = view("less than $ 1 million came from outside North America .");
        let at = w.iter().position(|token| token == "1").expect("amount");
        assert_eq!(currency_property("", &w, at), "international");
        let w = view("$ 1.2 in other territories .");
        let at = w.iter().position(|token| token == "1.2").expect("amount");
        assert_eq!(currency_property("", &w, at), "international");
        let w = view("$ 32 million in North America .");
        let at = w.iter().position(|token| token == "32").expect("amount");
        assert_eq!(currency_property("", &w, at), "america");
    }
    use crate::query::reply::ConsistencyKind;

    #[test]
    fn a_copula_object_ends_at_its_clause() {
        let (subject, object, negative) = copula_claim(
            "A loop with no iterable is not an unknown control shape, and a sequence that is one loop is a body.",
        )
        .expect("claim");
        assert!(negative);
        assert_eq!(object, "an unknown control shape");
        assert!(subject.contains("loop"), "{subject}");

        let (_, object, negative) =
            copula_claim("The loop is measured; a multi-guard chain refuses.").expect("claim");
        assert!(!negative);
        assert_eq!(object, "measured");

        let (_, object, _) =
            copula_claim("The language is a tool, a library, and a runtime.").expect("list");
        assert_eq!(object, "a tool a library and a runtime");
    }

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
    fn a_bounded_review_count_binds_to_the_reviewed_work() {
        let tokens = |text: &str| crate::reader::tokenize(text);
        let active = tokens("less than 24 critics reviewed the film");
        assert_eq!(
            review_count_role(&active, 2),
            Some((Some("film".to_string()), "review".to_string()))
        );
        let passive = tokens("the film was reviewed by less than 77 people");
        assert_eq!(
            review_count_role(&passive, 7),
            Some((None, "review".to_string()))
        );
        // A bare count is existential; only a bound is a total.
        assert_eq!(
            review_count_role(&tokens("24 critics reviewed the film"), 0),
            None
        );
        assert_eq!(
            review_count_role(&tokens("seven critics gave the film a score"), 0),
            None
        );
    }

    #[test]
    fn number_words_are_a_closed_table() {
        assert_eq!(number_word("twenty-three"), Some(23));
        assert_eq!(number_word("ninety"), Some(90));
        assert_eq!(number_word("zero"), Some(0));
        assert_eq!(number_word("twenty-zero"), None);
        assert_eq!(number_word("twenty-first"), None);
        assert_eq!(number_word("twentythree"), None);
        assert_eq!(number_word("thousand"), None);
    }

    #[test]
    fn grouped_and_decimal_commas_are_read_as_one_number() {
        assert_eq!(normalize_numbers("1,735,880 copies"), "1735880 copies");
        assert_eq!(normalize_numbers("1,5 million"), "1.5 million");
        assert_eq!(normalize_numbers("1,000,000"), "1000000");
    }

    #[test]
    fn measurements_compare_only_when_their_dates_overlap() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let verbs = verb_set(&wordnet);
        let measure = |sentence: &str| {
            read_bound_measurements(sentence, &verbs, &wordnet, Binding::default())
        };
        let earlier = measure("The album sold under 1.4 million copies as of March 23 , 2014 .");
        let later = measure("As of June 23 , 2015 , the album has sold 1,735,880 copies .");
        let mut apart = earlier.clone();
        apart.extend(later);
        assert!(
            quantity_conflicts(&apart, &BTreeMap::new()).is_empty(),
            "{apart:?}"
        );

        let same = measure("As of March 23 , 2014 , the album has sold 2 million copies .");
        let mut together = earlier;
        together.extend(same);
        assert_eq!(quantity_conflicts(&together, &BTreeMap::new()).len(), 1);
    }

    #[test]
    fn an_attribution_frame_is_not_the_subject() {
        let sentence =
            "According to the British Phonographic Industry , Westlife has been certified .";
        let tokens = crate::reader::tokenize(sentence);
        let has = tokens.iter().position(|token| token == "has").unwrap();
        assert_eq!(subject_phrase(sentence, &tokens, has), "westlife");
    }

    #[test]
    fn a_life_event_with_two_dates_conflicts() {
        let scope = Scope {
            start: 1,
            end: 1,
            label: "whole document".to_string(),
        };
        let text = "=== page 1 ===\nStephen Bruner ( born October 19 , 1984 ) , better known as Thundercat .\nStephen Bruner was born on October 18 , 1984 .\n";
        let conflicts = event_date_conflicts(text, &scope, &BTreeMap::new());
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].kind, "event_date");
    }

    #[test]
    fn a_percentage_is_one_property_across_rating_and_score() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let verbs = verb_set(&wordnet);
        let properties = |sentence: &str| {
            read_bound_measurements(sentence, &verbs, &wordnet, Binding::default())
                .into_iter()
                .map(|measurement| measurement.property)
                .collect::<Vec<_>>()
        };
        assert!(
            properties("The film scored less than 76 % on Rotten Tomatoes .")
                .contains(&"percent".to_string())
        );
        assert!(
            properties("On Rotten Tomatoes the film has a rating of 76 % .")
                .contains(&"percent".to_string())
        );
    }

    #[test]
    fn a_currency_amount_takes_its_measure_phrase() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let verbs = verb_set(&wordnet);
        let properties = |sentence: &str| {
            read_bound_measurements(sentence, &verbs, &wordnet, Binding::default())
                .into_iter()
                .map(|measurement| measurement.property)
                .collect::<Vec<_>>()
        };
        assert!(
            properties("On opening day , the film earned over $ 3.7 million .")
                .contains(&"day".to_string())
        );
        assert!(
            properties("The film grossed $ 25.8 million in North America .")
                .contains(&"america".to_string())
        );
        assert!(
            properties("In its opening weekend , the film grossed $ 10.1 million .")
                .contains(&"weekend".to_string())
        );
    }

    #[test]
    fn a_month_beside_a_number_is_not_a_verb() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let verbs = verb_set(&wordnet);
        let tokens =
            crate::reader::tokenize("By 23 March 2014 , the album sold 1.5 million copies .");
        let verb = main_verb(
            "By 23 March 2014 , the album sold 1.5 million copies .",
            &tokens,
            &verbs,
            &wordnet,
        )
        .map(|(_, verb)| verb.clone());
        assert_eq!(verb.as_deref(), Some("sold"));
    }

    #[test]
    fn a_fronted_pp_ends_at_the_comma_before_the_subject() {
        let subject = |sentence: &str, verb: &str| {
            let tokens = crate::reader::tokenize(sentence);
            let index = tokens.iter().position(|token| token == verb).unwrap();
            subject_phrase(sentence, &tokens, index)
        };
        assert_eq!(
            subject("In London , the film has a rating .", "has"),
            "film"
        );
        assert_eq!(
            subject("As of March 23 , 2014 , the album has sold .", "has"),
            "album"
        );
        assert_eq!(
            subject(
                "In London , Paris , and Rome , the film has a rating .",
                "has"
            ),
            "film"
        );
    }

    #[test]
    fn a_year_range_is_not_an_event_date() {
        assert_eq!(extract_year("in 2014 the film was released"), Some(2014));
        assert_eq!(extract_year("between 1998 and 2014 the band toured"), None);
    }

    #[test]
    fn a_pronoun_binds_to_the_documents_unique_description() {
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
        let text = "=== page 1 ===\nOn Metacritic the film has a score of 59 out of 100 .\nBased on 12 critics , it had a score of 60/100 .\n";
        let reply = check(
            "is this document logical?",
            Some(text),
            &scope,
            &wordnet,
            None,
            ConsistencyKind::Logical,
        )
        .expect("check")
        .to_string();
        assert!(reply.contains("quantity_range"), "{reply}");
    }

    fn fact(subject: &str, state: &str, polarity: bool, page: usize, sentence: &str) -> Fact {
        Fact {
            subject: subject.to_string(),
            state: state.to_string(),
            polarity,
            year: None,
            scope: None,
            measurement: None,
            quantifier: None,
            class_scope: None,
            page,
            sentence: sentence.to_string(),
        }
    }

    #[test]
    fn quoted_speech_and_cross_page_actions_are_not_contradictions() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let quoted = vec![
            fact("go", "go", true, 138, "\"Go back,\" Namri said."),
            fact(
                "go",
                "go",
                false,
                179,
                "\"You don't have to go,\" Leto said.",
            ),
        ];
        assert!(
            polarity_pairs(&quoted, &wordnet, &[], &BTreeSet::new()).is_empty(),
            "quoted speech is not a contradiction"
        );
        let necessary = vec![
            fact("clause", "span", true, 1, "The clause is a span."),
            fact(
                "clause",
                "span",
                false,
                1,
                "A clause is never asserted without a span.",
            ),
        ];
        assert!(
            polarity_pairs(&necessary, &wordnet, &[], &BTreeSet::new()).is_empty(),
            "never ... without ... is a necessary condition, not a denial"
        );
        let malformed = vec![
            fact("own the", "file", true, 341, "you own the file."),
            fact("own the", "file", false, 342, "you do not own the file."),
        ];
        assert!(
            polarity_pairs(&malformed, &wordnet, &[], &BTreeSet::new()).is_empty(),
            "a subject ending in a function word is a parse fragment"
        );
        let deictic = vec![
            fact(
                "code",
                "compile",
                true,
                102,
                "For instance, this code will compile.",
            ),
            fact(
                "code",
                "compile",
                false,
                145,
                "For example, this code won't compile.",
            ),
        ];
        assert!(
            polarity_pairs(&deictic, &wordnet, &[], &BTreeSet::new()).is_empty(),
            "this code is page-local; two examples may compile and not compile"
        );
        let action = vec![
            fact("jessica", "turned", true, 185, "Jessica turned."),
            fact("jessica", "turned", false, 63, "Jessica did not turn."),
        ];
        let pairs = polarity_pairs(&action, &wordnet, &[], &BTreeSet::new());
        assert_eq!(pairs.len(), 1);
        assert!(
            pairs[0].revision,
            "a cross-page action is a revision candidate"
        );
    }

    #[test]
    fn repeated_identical_facts_collapse_to_one_polarity_pair() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let mut facts = Vec::new();
        for _ in 0..100 {
            facts.push(fact(
                "door",
                "open",
                true,
                1,
                "The door is open.",
            ));
            facts.push(fact(
                "door",
                "open",
                false,
                1,
                "The door is not open.",
            ));
        }
        let pairs = polarity_pairs(&facts, &wordnet, &[], &BTreeSet::new());
        assert_eq!(pairs.len(), 1);
    }

    #[test]
    fn different_measurement_scopes_are_not_a_contradiction() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let scope = Scope {
            start: 1,
            end: 1,
            label: "whole document".to_string(),
        };
        // Two counts with different declared scopes measure different things.
        let text = "=== page 1 ===
Measured on tmpagent/ts: 5 of 6 functions explain.
Measured on the workspace: 8 functions satisfied.
";
        let reply = check(
            "is this document logical?",
            Some(text),
            &scope,
            &wordnet,
            None,
            ConsistencyKind::Logical,
        )
        .expect("check")
        .to_string();
        assert!(!reply.contains("quantity_range"), "{reply}");
        // Two descriptions of different mechanisms are not one quantity.
        let text = "=== page 1 ===
A filter then a map is two effects.
A filter, a map, and a reduction compose three effects.
";
        let reply = check(
            "is this document logical?",
            Some(text),
            &scope,
            &wordnet,
            None,
            ConsistencyKind::Logical,
        )
        .expect("check")
        .to_string();
        assert!(!reply.contains("quantity_range"), "{reply}");
    }

    #[test]
    fn a_description_binds_to_the_documents_unique_name() {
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
        let bound = "=== page 1 ===\nThe Night Before has a rating of more than 75 % .\nOn Rotten Tomatoes the film has a rating of 72 % .\n";
        let reply = check(
            "is this document logical?",
            Some(bound),
            &scope,
            &wordnet,
            None,
            ConsistencyKind::Logical,
        )
        .expect("check")
        .to_string();
        assert!(reply.contains("quantity_range"), "{reply}");

        // Two names leave no unique topic, so the description does not bind.
        let rival = "=== page 1 ===\nThe Night Before has a rating of more than 75 % .\nThe Other Film has a rating of 72 % .\n";
        let reply = check(
            "is this document logical?",
            Some(rival),
            &scope,
            &wordnet,
            None,
            ConsistencyKind::Logical,
        )
        .expect("check")
        .to_string();
        assert!(!reply.contains("quantity_range"), "{reply}");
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

    #[test]
    fn a_reported_object_binds_and_a_prepositional_name_does_not() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        // A fronted participle leaves the clause subject `the film Paranoia`;
        // the reporting clause binds the name in object position, not the
        // source `Rotten Tomatoes`.
        let text = "=== page 1 ===\nAveraged over 100 critics , the film Paranoia rated under 3.75/10 .\nRotten Tomatoes , a review aggregator , reports that 6 % of 100 critics have given Paranoia a positive review , with an average rating of 3.8/10 .\n";
        let view = measurement_view(text, &wordnet);
        assert!(
            view.keys
                .iter()
                .any(|key| key.entity == "paranoia" && key.property == "average rating/10"),
            "{:?}",
            view.keys
                .iter()
                .map(|key| (&key.entity, &key.property))
                .collect::<Vec<_>>()
        );
        let scope = Scope {
            start: 1,
            end: 1,
            label: "whole document".to_string(),
        };
        let reply = check(
            "is this document logical?",
            Some(text),
            &scope,
            &wordnet,
            None,
            ConsistencyKind::Logical,
        )
        .expect("check")
        .to_string();
        assert!(reply.contains("quantity_range"), "{reply}");
        // A name after a preposition is an adjunct, not the measured entity.
        let adjunct = "=== page 1 ===\nThe agency reports that 5 people died in Paris .\n";
        let view = measurement_view(adjunct, &wordnet);
        assert!(
            view.keys.iter().all(|key| key.entity != "paris"),
            "{:?}",
            view.keys
                .iter()
                .map(|key| (&key.entity, &key.property))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn headline_total_vs_itemized_sum_flags_mismatch_and_passes_when_exact() {
        let scope = Scope {
            start: 1,
            end: 1,
            label: "document".to_string(),
        };
        let bad = "=== page 1 ===\nThe total budget is $100,000. Item A costs $40,000. Item B costs $35,000. Item C costs $35,000.\n";
        let conflicts = headline_total_conflicts(bad, &scope);
        assert_eq!(conflicts.len(), 1, "{conflicts:?}");
        assert_eq!(conflicts[0].kind, "sum_mismatch");
        assert!(conflicts[0].detail.contains("100000"), "{}", conflicts[0].detail);
        assert!(conflicts[0].detail.contains("110000"), "{}", conflicts[0].detail);
        assert!(conflicts[0].detail.contains("10000"), "{}", conflicts[0].detail);

        let good = "=== page 1 ===\nThe total budget is $100,000. Item A costs $40,000. Item B costs $35,000. Item C costs $25,000.\n";
        assert!(headline_total_conflicts(good, &scope).is_empty());
    }

    #[test]
    fn count_discrepancy_flags_repeated_verb_count_mismatch() {
        let scope = Scope {
            start: 1,
            end: 2,
            label: "document".to_string(),
        };
        let doc = "=== page 1 ===\nThe study began enrolling 240 adult patients.\n=== page 2 ===\nThe study enrolled 220 patients in the final analysis.\n";
        let conflicts = count_discrepancy_conflicts(doc, &scope);
        assert_eq!(conflicts.len(), 1, "{conflicts:?}");
        assert_eq!(conflicts[0].kind, "count_discrepancy");
        assert!(conflicts[0].detail.contains("240") && conflicts[0].detail.contains("220"));
    }
}
