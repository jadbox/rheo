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
    /// A possessive names the possessor, not the head of the phrase.
    Possessive {
        possessor: String,
        head: String,
    },
    /// The only entity is inside a relative clause; the matrix subject or
    /// object is a description the ledger does not carry.
    Relative(String),
    /// A pronoun whose antecedent is in an earlier sentence.
    Pronoun(String),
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
            Unparsed::Possessive { possessor, head } => write!(
                formatter,
                "`{possessor}` is a possessor, not the head of the phrase; `{head}` is not an entity"
            ),
            Unparsed::Relative(phrase) => write!(
                formatter,
                "`{phrase}` is inside a relative clause; the matrix subject or object is not an entity"
            ),
            Unparsed::Pronoun(pronoun) => write!(
                formatter,
                "`{pronoun}` is a pronoun; the reader does not resolve an antecedent across sentences"
            ),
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
    let aliases = aliases(index);
    let by = tokens.iter().position(|token| token == "by");
    let Some((kind_position, kind)) = kind_of_question(&tokens, graph, wordnet) else {
        return Err(Unparsed::NoKind(unknown_word(&tokens, wordnet)));
    };
    let entity = entity_match_matrix(&tokens, &aliases, kind_position)?;
    if let Some((id, _, end, true)) = &entity {
        let head = tokens.get(*end).cloned().unwrap_or_default();
        return Err(Unparsed::Possessive {
            possessor: display(index, id),
            head,
        });
    }
    if entity.is_none()
        && let Some(pronoun) = subject_pronoun(&tokens[..kind_position])
    {
        return Err(Unparsed::Pronoun(pronoun));
    }
    let passive = tokens[..kind_position].iter().any(|token| {
        matches!(
            token.as_str(),
            "was" | "were" | "is" | "are" | "been" | "being"
        )
    });
    let answer = answer_slot(
        entity.as_ref().map(|(_, position, _, _)| *position),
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
    let mention = entity.map(|(id, _, _, _)| (id, answer.other()));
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

pub fn select<'a>(
    index: &IndexReport,
    graph: &'a GraphReport,
    selection: &Selection,
) -> Vec<&'a EventRow> {
    let short = short_name_map(index);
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
            Some((id, slot)) => event
                .roles
                .get(slot.role())
                .is_some_and(|value| role_matches(&short, index, value, id)),
            None => true,
        })
        .filter(|event| event.roles.contains_key(selection.answer.role()))
        .collect()
}

pub fn aliases(index: &IndexReport) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for entity in index.admitted() {
        let surfaces: BTreeSet<String> = entity_surfaces(entity).map(str::to_string).collect();
        for surface in surfaces {
            let tokens = tokenize(&surface);
            if !tokens.is_empty() {
                out.push((entity.id.clone(), tokens));
            }
        }
    }
    for (token, id) in short_name_map(index) {
        out.push((id, vec![token]));
    }
    out.sort_by_key(|left| std::cmp::Reverse(left.1.len()));
    out
}

/// Lowercased, with a trailing `'s`/`’s` possessive stripped: the comparison
/// stem for a name.
fn possessive_stem(word: &str) -> String {
    let lower = word.to_lowercase();
    lower
        .strip_suffix("'s")
        .or_else(|| lower.strip_suffix("’s"))
        .unwrap_or(&lower)
        .to_string()
}

/// Every surface of an entity — aliases, display, id — as borrowed strings.
fn entity_surfaces(entity: &crate::index::Entity) -> impl Iterator<Item = &str> {
    entity
        .aliases
        .iter()
        .map(String::as_str)
        .chain(std::iter::once(entity.display.as_str()))
        .chain(std::iter::once(entity.id.as_str()))
}

/// A unique name token maps to one admitted entity. A title, a stopword, a
/// direct alias, or a tie is not a short name. The ledger is unchanged; this
/// is a query-time resolution and a role-alias bridge.
pub fn short_name_map(index: &IndexReport) -> BTreeMap<String, String> {
    let mut direct: BTreeSet<String> = BTreeSet::new();
    let mut token_entities: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for entity in index.admitted() {
        let surfaces: BTreeSet<String> = entity_surfaces(entity).map(str::to_string).collect();
        for surface in surfaces {
            let tokens = tokenize(&surface);
            if tokens.is_empty() {
                continue;
            }
            if tokens.len() == 1 {
                direct.insert(tokens[0].clone());
            }
            // A short name is the first token of a two-token name
            // (`Gurney Halleck`, `Mipham Namgyal`). A modifier of a longer
            // concept (`Bohr Atomic Physics`) is not a short name for the
            // person Bohr.
            if tokens.len() == 2 {
                let token = &tokens[0];
                if token.len() >= 3 && !short_name_excluded(token) {
                    token_entities
                        .entry(token.clone())
                        .or_default()
                        .insert(entity.id.clone());
                }
            }
        }
    }
    token_entities
        .into_iter()
        .filter(|(token, ids)| ids.len() == 1 && !direct.contains(token))
        .filter_map(|(token, ids)| ids.into_iter().next().map(|id| (token, id)))
        .collect()
}

fn short_name_excluded(token: &str) -> bool {
    const TITLES: &[&str] = &[
        "baron", "lady", "lord", "sir", "dame", "dr", "mr", "mrs", "ms", "miss", "saint", "st",
        "king", "queen", "prince", "princess", "general", "captain", "major", "colonel", "father",
        "mother", "brother", "sister", "uncle", "aunt", "emperor", "empress", "reverend", "the",
    ];
    TITLES.contains(&token) || stopword(token) || is_question_word(token)
}

/// The event role names a candidate surface whose unique short name is the
/// admitted query entity (`Mipham` -> `Mipham Namgyal`). The ledger role keeps
/// its source-attested candidate id; the query answer is the admitted entity.
pub fn role_matches(
    short: &BTreeMap<String, String>,
    index: &IndexReport,
    value: &str,
    id: &str,
) -> bool {
    if value == id {
        return true;
    }
    let Some(entity) = index.entities.iter().find(|entity| entity.id == value) else {
        return false;
    };
    if entity.status == "admitted" {
        return false;
    }
    short.get(value).is_some_and(|mapped| mapped == id)
        || entity.display.split_whitespace().any(|token| {
            short
                .get(&token.to_lowercase())
                .is_some_and(|mapped| mapped == id)
        })
}

/// A source-attested candidate entity that is not admitted. A one-mention name
/// is a labelled candidate mention, not a hard refusal.
pub fn candidate_entity<'a>(
    index: &'a IndexReport,
    word: &str,
) -> Option<&'a crate::index::Entity> {
    let stem = possessive_stem(word);
    let mut found = Vec::new();
    for entity in &index.entities {
        if entity.status == "admitted" {
            continue;
        }
        if entity_surfaces(entity)
            .any(|surface| tokenize(surface).iter().any(|token| token.as_str() == stem))
        {
            found.push(entity);
        }
    }
    (found.len() == 1).then(|| found[0])
}

/// Admitted entities whose given name (first token of a **two-token** name) is
/// `name`: a bare title-case name is inferred to name the full entity (`Paul` ->
/// `Paul Atreides`). This is a query-time bridge, never an observed identity;
/// the roster stays the only authoritative alias source. Three-token concepts
/// (`Bohr Atomic Physics`) are not names, so they never answer a bare `Bohr`.
pub fn given_name_candidates<'a>(
    index: &'a IndexReport,
    name: &str,
) -> Vec<&'a crate::index::Entity> {
    let stem = possessive_stem(name);
    index
        .admitted()
        .filter(|entity| {
            entity_surfaces(entity).any(|surface| {
                let tokens = tokenize(surface);
                tokens.len() == 2 && tokens.first().is_some_and(|token| token.as_str() == stem)
            })
        })
        .collect()
}

/// A relative marker after the question word begins an embedded clause.
/// `Who` at position zero is the question word, not a relative marker.
fn is_relative_marker(tokens: &[String], position: usize) -> bool {
    position > 0
        && matches!(
            tokens[position].as_str(),
            "who" | "whom" | "whose" | "which" | "that"
        )
}

/// A subject pronoun whose antecedent is not in this sentence.
fn subject_pronoun(tokens: &[String]) -> Option<String> {
    tokens
        .iter()
        .find(|token| {
            matches!(
                token.as_str(),
                "i" | "we" | "you" | "he" | "she" | "it" | "they"
            )
        })
        .cloned()
}

/// A verb is embedded when the nearest content word before it is an
/// infinitive `to` or a relative marker. `who killed` is the matrix in
/// `Who killed the man who served X?`; `served` is embedded.
fn is_embedded(tokens: &[String], position: usize) -> bool {
    let mut previous = position;
    while previous > 0 {
        previous -= 1;
        if crate::closure::is_auxiliary(&tokens[previous]) {
            continue;
        }
        if tokens[previous] == "to" {
            return true;
        }
        return is_relative_marker(tokens, previous);
    }
    false
}

/// Strip a possessive `'s` before matching, and remember which tokens carried
/// it. `Jessica's` names Jessica as a possessor; it does not become Jessica.
fn normalize_possessives(tokens: &[String]) -> (Vec<String>, Vec<bool>) {
    let mut normalized = Vec::with_capacity(tokens.len());
    let mut possessive = Vec::with_capacity(tokens.len());
    for token in tokens {
        match token
            .strip_suffix("'s")
            .or_else(|| token.strip_suffix("’s"))
        {
            Some(base) => {
                normalized.push(base.to_string());
                possessive.push(true);
            }
            None => {
                normalized.push(token.clone());
                possessive.push(false);
            }
        }
    }
    (normalized, possessive)
}

/// The longest alias at `index`, and the ambiguity if two entities tie.
fn match_at(
    tokens: &[String],
    aliases: &[(String, Vec<String>)],
    index: usize,
) -> Result<Option<(String, usize)>, Unparsed> {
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
        return Ok(None);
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
    Ok(Some((best[0].clone(), longest)))
}

/// Every non-overlapping entity mention: id, start token, length.
pub fn entity_spans(
    tokens: &[String],
    aliases: &[(String, Vec<String>)],
) -> Result<Vec<(String, usize, usize)>, Unparsed> {
    let (normalized, _) = normalize_possessives(tokens);
    let mut out = Vec::new();
    let mut index = 0;
    while index < normalized.len() {
        match match_at(&normalized, aliases, index)? {
            Some((id, length)) => {
                out.push((id, index, length));
                index += length;
            }
            None => index += 1,
        }
    }
    Ok(out)
}

pub fn entity_match(
    tokens: &[String],
    aliases: &[(String, Vec<String>)],
) -> Result<Option<(String, usize)>, Unparsed> {
    let (normalized, _) = normalize_possessives(tokens);
    for index in 0..normalized.len() {
        // The longest matching alias wins: `HTML5 Cookbook` is more specific
        // than `HTML5`. Ambiguity remains when two entities tie at that length.
        if let Some((id, _)) = match_at(&normalized, aliases, index)? {
            return Ok(Some((id, index)));
        }
    }
    Ok(None)
}

/// A token is inside a relative clause when it follows the relative marker and
/// precedes the matrix verb (or follows the matrix verb when the relative comes
/// after it). The antecedent immediately before the marker is outside.
pub fn inside_relative(tokens: &[String], start: usize, kind: usize) -> bool {
    (1..tokens.len()).any(|marker| {
        is_relative_marker(tokens, marker)
            && if kind > marker {
                start > marker && start < kind
            } else {
                start > marker
            }
    })
}

/// The matrix entity: the first mention outside a relative clause. If every
/// mention is inside the relative clause, the description that is the matrix
/// subject or object is not an entity, so refuse instead of binding a part.
pub fn entity_match_matrix(
    tokens: &[String],
    aliases: &[(String, Vec<String>)],
    kind: usize,
) -> Result<Option<(String, usize, usize, bool)>, Unparsed> {
    let (_, possessive) = normalize_possessives(tokens);
    let spans = entity_spans(tokens, aliases)?;
    if let Some((id, start, length)) = spans
        .iter()
        .find(|(_, start, _)| !inside_relative(tokens, *start, kind))
    {
        let last = start + length - 1;
        return Ok(Some((
            id.clone(),
            *start,
            *start + *length,
            possessive[last],
        )));
    }
    if let Some((id, _, _)) = spans.first() {
        return Err(Unparsed::Relative(id.clone()));
    }
    Ok(None)
}

/// Every entity mention outside the relative clause, with the possessive flag.
pub fn entity_matches_matrix(
    tokens: &[String],
    aliases: &[(String, Vec<String>)],
    kind: usize,
) -> Result<Vec<(String, usize, usize, bool)>, Unparsed> {
    let (_, possessive) = normalize_possessives(tokens);
    let spans = entity_spans(tokens, aliases)?;
    let mut out = Vec::new();
    for (id, start, length) in &spans {
        if inside_relative(tokens, *start, kind) {
            continue;
        }
        let last = start + length - 1;
        out.push((id.clone(), *start, *start + *length, possessive[last]));
    }
    if out.is_empty()
        && let Some((id, _, _)) = spans.first()
    {
        return Err(Unparsed::Relative(id.clone()));
    }
    Ok(out)
}

fn preposition_before(tokens: &[String], start: usize) -> bool {
    start > 0
        && matches!(
            tokens[start - 1].as_str(),
            "about"
                | "with"
                | "to"
                | "for"
                | "from"
                | "by"
                | "of"
                | "in"
                | "on"
                | "at"
                | "into"
                | "through"
        )
}

fn push_unique(out: &mut Vec<Selection>, selection: Selection) {
    if !out.iter().any(|seen| {
        seen.kind == selection.kind
            && seen.mention == selection.mention
            && seen.answer == selection.answer
            && seen.passive == selection.passive
    }) {
        out.push(selection);
    }
}

/// Every plausible reading of an event question. The single-shot `compile`
/// commits to one kind, one entity, and one slot; this keeps the alternatives
/// so the consensus gate can abstain when they disagree.
pub fn compile_alternatives(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<Vec<Selection>, Unparsed> {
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
    let aliases = aliases(index);
    let by = tokens.iter().position(|token| token == "by");
    let kinds = kinds_of_question(&tokens, graph, wordnet);
    if kinds.is_empty() {
        return Err(Unparsed::NoKind(unknown_word(&tokens, wordnet)));
    }
    let top = kinds[0].2;
    let who_question = tokens
        .first()
        .is_some_and(|token| matches!(token.as_str(), "who" | "whom" | "whose"));
    let mut out = Vec::new();
    for (kind_position, kind, _) in kinds.into_iter().filter(|(_, _, score)| *score == top) {
        let passive = tokens[..kind_position].iter().any(|token| {
            matches!(
                token.as_str(),
                "was" | "were" | "is" | "are" | "been" | "being"
            )
        });
        let spans = entity_matches_matrix(&tokens, &aliases, kind_position)?;
        let mut viable: Vec<(String, usize, usize)> = Vec::new();
        let mut possessive_here: Option<(String, usize)> = None;
        for (id, start, end, possessive) in spans {
            if possessive {
                if possessive_here.is_none() {
                    possessive_here = Some((id, end));
                }
                continue;
            }
            viable.push((id, start, end));
        }
        if viable.is_empty() {
            if let Some((id, end)) = &possessive_here {
                return Err(Unparsed::Possessive {
                    possessor: display(index, id),
                    head: tokens.get(*end).cloned().unwrap_or_default(),
                });
            }
            if let Some(pronoun) = subject_pronoun(&tokens[..kind_position]) {
                return Err(Unparsed::Pronoun(pronoun));
            }
            let answer = answer_slot(None, by, kind_position, passive);
            if who_question && answer == Slot::Subject {
                let trailing: Vec<&str> = tokens[kind_position + 1..]
                    .iter()
                    .map(String::as_str)
                    .filter(|token| !trailing_word(token))
                    .collect();
                if !trailing.is_empty() {
                    return Err(Unparsed::NoEntity(trailing.join(" ")));
                }
            }
            push_unique(
                &mut out,
                Selection {
                    kind,
                    mention: None,
                    answer,
                    passive,
                },
            );
            continue;
        }
        let primary = &viable[0];
        let mut candidates = vec![primary.clone()];
        if primary.1 < kind_position {
            if let Some(after) = viable
                .iter()
                .filter(|(_, start, _)| *start >= kind_position)
                .min_by_key(|(_, start, _)| *start)
                && !preposition_before(&tokens, after.1)
            {
                candidates.push(after.clone());
            }
        } else if let Some(before) = viable
            .iter()
            .filter(|(_, _, end)| *end <= kind_position)
            .max_by_key(|(_, start, _)| *start)
            && !preposition_before(&tokens, before.1)
        {
            candidates.push(before.clone());
        }
        for (id, start, _) in candidates {
            let answer = answer_slot(Some(start), by, kind_position, passive);
            push_unique(
                &mut out,
                Selection {
                    kind: kind.clone(),
                    mention: Some((id, answer.other())),
                    answer,
                    passive,
                },
            );
        }
    }
    if out.is_empty() {
        return Err(Unparsed::NoEntity(
            tokens
                .iter()
                .filter(|token| !is_question_word(token))
                .cloned()
                .collect::<Vec<_>>()
                .join(" "),
        ));
    }
    Ok(out)
}

/// The answer only when every non-empty reading selects the **same event set**.
/// A count or a first page depends on the events, not only the answer entities.
pub fn select_consensus_events<'a>(
    index: &IndexReport,
    graph: &'a GraphReport,
    selections: &[Selection],
) -> Result<(Selection, Vec<&'a EventRow>, usize), Vec<String>> {
    let mut readings: Vec<(Selection, Vec<&'a EventRow>, BTreeSet<String>)> = Vec::new();
    for selection in selections {
        let events = select(index, graph, selection);
        if events.is_empty() {
            continue;
        }
        let ids: BTreeSet<String> = events.iter().map(|event| event.id.clone()).collect();
        readings.push((selection.clone(), events, ids));
    }
    if readings.is_empty() {
        return Ok((selections[0].clone(), Vec::new(), selections.len()));
    }
    let first_ids = &readings[0].2;
    if readings.iter().any(|(_, _, ids)| ids != first_ids) {
        let readings = readings
            .iter()
            .map(|(selection, events, _)| {
                let mention = selection
                    .mention
                    .as_ref()
                    .map(|(id, slot)| format!("{} as {}", display(index, id), slot.role()))
                    .unwrap_or_else(|| "no mention".to_string());
                format!(
                    "{} with {mention} -> {} events",
                    selection.kind,
                    events.len()
                )
            })
            .collect();
        return Err(readings);
    }
    let best = readings
        .into_iter()
        .max_by_key(|(_, events, _)| events.len())
        .expect("a non-empty reading");
    Ok((best.0, best.1, selections.len()))
}

/// The answer only when every non-empty reading selects the same answer slot
/// and the same entities. A disagreement is a refusal, not a coin flip.
pub fn select_consensus<'a>(
    index: &IndexReport,
    graph: &'a GraphReport,
    selections: &[Selection],
) -> Result<(Selection, Vec<&'a EventRow>, usize), Vec<String>> {
    let mut readings: Vec<(Selection, Vec<&'a EventRow>, BTreeSet<String>)> = Vec::new();
    for selection in selections {
        let events = select(index, graph, selection);
        let answers: BTreeSet<String> = events
            .iter()
            .filter_map(|event| event.roles.get(selection.answer.role()).cloned())
            .collect();
        if !answers.is_empty() {
            readings.push((selection.clone(), events, answers));
        }
    }
    if readings.is_empty() {
        return Ok((selections[0].clone(), Vec::new(), selections.len()));
    }
    let (first_selection, _, first_answers) = &readings[0];
    let agree = readings.iter().all(|(selection, _, answers)| {
        selection.answer == first_selection.answer && answers == first_answers
    });
    if !agree {
        let readings = readings
            .iter()
            .map(|(selection, _, answers)| {
                let mention = selection
                    .mention
                    .as_ref()
                    .map(|(id, slot)| format!("{} as {}", display(index, id), slot.role()))
                    .unwrap_or_else(|| "no mention".to_string());
                let answers = answers
                    .iter()
                    .map(|id| display(index, id))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{} with {mention} -> {answers}", selection.kind)
            })
            .collect();
        return Err(readings);
    }
    let best = readings
        .into_iter()
        .max_by_key(|(_, events, _)| events.len())
        .expect("a non-empty reading");
    Ok((best.0, best.1, selections.len()))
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
    let (normalized, _) = normalize_possessives(tokens);
    let mut out: Vec<(String, usize)> = Vec::new();
    let mut covered = 0usize;
    for index in 0..normalized.len() {
        if index < covered {
            continue;
        }
        let mut found = BTreeSet::new();
        let mut longest = 0usize;
        for (id, alias) in aliases {
            if normalized[index..].starts_with(alias) {
                found.insert(id.clone());
                longest = longest.max(alias.len());
            }
        }
        if longest == 0 {
            continue;
        }
        covered = index + longest;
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
    let (normalized, _) = normalize_possessives(&tokens);
    // A word is only known if it sits inside a *matched* alias. `Paul` is not
    // an entity because `Paul Atreides` contains the word: a suggestion is not
    // a merge, and dropping the name would confirm the claim on the other
    // entity alone.
    let mut covered = BTreeSet::new();
    for (_, alias) in aliases(index) {
        for start in 0..normalized.len() {
            if normalized[start..].starts_with(&alias) {
                covered.extend(start..start + alias.len());
            }
        }
    }
    for (position, word) in words.iter().enumerate() {
        if position == 0 || !word.chars().next().is_some_and(char::is_uppercase) {
            continue;
        }
        let lower = normalized[position].clone();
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
/// Returns `true` when `aliases(index).iter().any(|(_, alias)| alias.iter().any(|token| token.as_str() == stem))`.
pub fn alias_token(index: &IndexReport, word: &str) -> bool {
    let stem = possessive_stem(word);
    aliases(index)
        .iter()
        .any(|(_, alias)| alias.iter().any(|token| token.as_str() == stem))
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
    kinds_of_question(tokens, graph, wordnet)
        .into_iter()
        .next()
        .map(|(position, kind, _)| (position, kind))
}

/// Every attested matrix-kind candidate, best score first. A tie is a real
/// ambiguity the single-shot `kind_of_question` used to hide.
pub fn kinds_of_question(
    tokens: &[String],
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Vec<(usize, String, i32)> {
    let mut found: BTreeMap<String, (usize, i32)> = BTreeMap::new();
    for (position, token) in tokens.iter().enumerate() {
        if is_question_word(token) {
            continue;
        }
        // An infinitive complement or a relative clause is not the matrix
        // predicate. `tell to kill` answers `tell`; `the man who killed`
        // answers the verb outside the relative.
        if is_embedded(tokens, position) {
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
        let entry = found.entry(lemma).or_insert((position, score));
        if score > entry.1 || (score == entry.1 && position > entry.0) {
            *entry = (position, score);
        }
    }
    let mut out: Vec<(usize, String, i32)> = found
        .into_iter()
        .map(|(kind, (position, score))| (position, kind, score))
        .collect();
    // Preserve the old single-shot choice: highest score, then the later
    // position. The consensus gate consumes the whole top group.
    out.sort_by(|left, right| right.2.cmp(&left.2).then(right.0.cmp(&left.0)));
    out
}

/// The distinct kinds that tie at the top score. A yes/no or a comparison
/// refuses on such a tie; the first/aggregate path compares event sets.
pub fn competing_kinds(tokens: &[String], graph: &GraphReport, wordnet: &WordNet) -> Vec<String> {
    let kinds = kinds_of_question(tokens, graph, wordnet);
    let Some(top) = kinds.first().map(|(_, _, score)| *score) else {
        return Vec::new();
    };
    let distinct: BTreeSet<String> = kinds
        .into_iter()
        .filter(|(_, _, score)| *score == top)
        .map(|(_, kind, _)| kind)
        .collect();
    if distinct.len() > 1 {
        distinct.into_iter().collect()
    } else {
        Vec::new()
    }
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

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn an_infinitive_or_relative_verb_is_embedded() {
        let tokens = words("who did stilgar tell to kill agarves");
        assert!(is_embedded(&tokens, 5), "kill is the infinitive");
        assert!(!is_embedded(&tokens, 3), "tell is the matrix");
        let tokens = words("who did the man who killed agarves serve");
        assert!(is_embedded(&tokens, 5), "killed is in the relative");
        assert!(!is_embedded(&tokens, 7), "serve is the matrix");
        let tokens = words("who killed the man who served agarves");
        assert!(!is_embedded(&tokens, 1), "killed is the matrix");
        assert!(is_embedded(&tokens, 5), "served is in the relative");
    }

    #[test]
    fn a_possessive_is_the_possessor_not_the_head() {
        let tokens = tokenize("who did jessica's mother fear");
        assert_eq!(tokens[2], "jessica's");
        let (normalized, possessive) = normalize_possessives(&tokens);
        assert_eq!(normalized[2], "jessica");
        assert!(possessive[2]);
        assert!(!possessive[3]);
    }

    #[test]
    fn an_entity_inside_a_relative_is_not_the_matrix_entity() {
        let tokens = tokenize("who did the man who killed agarves serve");
        let aliases = vec![("agarves".to_string(), vec!["agarves".to_string()])];
        let result = entity_match_matrix(&tokens, &aliases, 7);
        assert!(matches!(result, Err(Unparsed::Relative(_))), "{result:?}");

        let tokens = tokenize("who did stilgar who killed agarves serve");
        let aliases = vec![
            ("stilgar".to_string(), vec!["stilgar".to_string()]),
            ("agarves".to_string(), vec!["agarves".to_string()]),
        ];
        let found = entity_match_matrix(&tokens, &aliases, 7)
            .expect("one matrix entity")
            .expect("a mention");
        assert_eq!(found.0, "stilgar");
    }

    #[test]
    fn unparsed_reasons_and_entity_mentions_are_stable() {
        assert_eq!(
            Unparsed::NoKind("death".to_string()).unknown(),
            "no attested death event"
        );
        assert_eq!(
            Unparsed::NoEntity("alice".to_string()).unknown(),
            "no entity named `alice` in this document"
        );
        let aliases = vec![("alice".to_string(), vec!["alice".to_string()])];
        let mentions = entity_mentions(&["alice".to_string(), "ran".to_string()], &aliases);
        assert_eq!(mentions, vec![("alice".to_string(), 0)]);
    }
}

#[cfg(test)]
mod generated_witness_short_name_excluded {
    use super::short_name_excluded;

    // Generated by scripts/witness_gen.py — do not edit; regenerate.
    #[test]
fn short_name_excluded_matches_the_union() {
    for (token, want) in [
        ("baron", true),
        ("and", true),
        ("who", true),
        ("", false),
        ("zzz", false),
        ("BARON", false),
        ("baronx", false),
    ] {
        assert_eq!(short_name_excluded(token), want, "{token:?}");
    }
}
}
