//! `rheo-llm ask`: a cited narrative question surface.
//!
//! This is a pilot, not a general reader. It supports the entity and event
//! questions declared by a document profile. Every row carries a page or a
//! method. The answer is a table plus caveats, not a free-form paragraph.

use rheo_reason::candidates::{
    Attestation, Candidate, CandidateSource, GateDecision, gate, normalize,
};
use rheo_reason::canonical::fnv1a64;
use rheo_reason::json::Json;
use rheo_reason::reader_cert;
use rheo_reason::realize::realize_answer;
use rheo_reason::translator::Lexicon;
use rheo_reason::{evaluate, parse_program};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

const DEFAULT_LIMIT: usize = 8;

#[derive(Clone, PartialEq, Eq)]
struct RelationQuery {
    relation: String,
    role: String,
    filter: Option<(String, String)>,
}

#[derive(Clone, PartialEq, Eq)]
enum Query {
    Entities,
    Relation(RelationQuery),
}

#[derive(Clone)]
struct Options {
    document: String,
    questions: Vec<String>,
    profile: Option<String>,
    limit: Option<usize>,
    json: bool,
    explain: bool,
    why: bool,
    refresh: bool,
    cache_dir: Option<String>,
    lexicon: Option<String>,
    through_page: Option<usize>,
    through_scope: Option<String>,
    as_of: Option<usize>,
    chapter: Option<usize>,
    section: Option<String>,
    pages: Option<String>,
    against: Option<String>,
    cert: Option<String>,
    what_if: Option<String>,
    suggest: bool,
    any: bool,
    all: bool,
    roster: Option<String>,
    states: Option<String>,
    scope_tag: Option<String>,
    retract: Option<String>,
    query_atom: Option<String>,
    /// `--test proof` asserts provenance, `--test support` asserts row support;
    /// a path names a golden answer. Both gates always run.
    test: Option<String>,
    /// Write a checkable answer certificate.
    answer_cert: Option<String>,
    /// Cross-domain join: the Rust source and the declared `term<TAB>SYMBOL` map.
    constants: Option<String>,
    map_path: Option<String>,
}

impl Options {
    /// The question currently being answered. `ask` answers the list one at a
    /// time so a batch reports each result on its own.
    fn question(&self) -> &str {
        self.questions
            .first()
            .map(String::as_str)
            .unwrap_or_default()
    }
}

struct Entity {
    id: String,
    display: String,
    aliases: Vec<Vec<String>>,
}

struct EntityRow {
    id: String,
    display: String,
    mentions: usize,
    /// The first mention, so a machine row carries a page and a quote.
    page: usize,
    quote: String,
}

#[derive(Clone)]
struct EventRow {
    id: String,
    event: String,
    page: usize,
    quote: String,
    sentence: String,
    scene: String,
    order: usize,
    roles: BTreeMap<String, String>,
}

struct VerifiedEvent {
    id: String,
    event: String,
    display: String,
    page: usize,
    quote: String,
    sentence: String,
}

#[derive(Clone)]
struct Scene {
    id: String,
    order: usize,
    start: usize,
    end: usize,
}

pub(crate) struct Page {
    pub(crate) number: usize,
    pub(crate) text: String,
}

type EventData = (
    String,
    usize,
    String,
    usize,
    String,
    BTreeMap<String, String>,
);

struct Scope {
    start_page: usize,
    end_page: usize,
    end_scope: Option<String>,
    admitted: usize,
    refused: usize,
    out_of_scope: usize,
}

struct Relation {
    id: String,
    label: String,
    cues: BTreeSet<String>,
    roles: Vec<String>,
    /// A state relation (alive/dead) is a timeline, not a punctual event.
    state: bool,
    /// Cues that take an agent when they are the active verb. A relation with
    /// no agent role cannot bind them; the question falls back to discovery.
    agent_cues: BTreeSet<String>,
}

struct Profile {
    dir: PathBuf,
    title: String,
    match_text: String,
    entities: PathBuf,
    events: Option<PathBuf>,
    roles: Option<PathBuf>,
    cue_lexicon: Option<PathBuf>,
    scopes: Option<PathBuf>,
    narrative: Option<PathBuf>,
    salience: String,
    limit: usize,
    entity_label: String,
    intersection_label: String,
    salience_phrases: Vec<String>,
    /// Profile-declared support markers. Empty means that obligation is not
    /// checked; the profile, not the CLI, owns the language.
    negation_cues: BTreeSet<String>,
    reported_cues: BTreeSet<String>,
    modal_cues: BTreeSet<String>,
    pronouns: BTreeSet<String>,
    /// Clause boundaries the profile declares (`as`, `while`, ...).
    /// Role binding is checked inside the clause that carries the cue.
    clause_markers: BTreeSet<String>,
    /// Passive voice markers (`was`, `were`, `been`, ...).
    passive_cues: BTreeSet<String>,
    /// Future markers; a future event is not an observed past event.
    future_cues: BTreeSet<String>,
    /// Conditional markers; a conditional event is not observed.
    conditional_cues: BTreeSet<String>,
    relations: Vec<Relation>,
}

struct ContextBlock {
    /// Preceding same-paragraph sentences that explain the manner.
    lines: Vec<String>,
    /// The first non-participant known entity in the earliest line.
    origin: Option<(String, String)>,
}

struct RejectedCandidate {
    candidate: Candidate,
    reason: String,
}

#[derive(Debug, Clone)]
struct Retry {
    from: String,
    to: String,
    slot: String,
    reason: String,
}

struct Answer<'a> {
    options: &'a Options,
    queries: &'a [Query],
    profile: &'a Profile,
    entities: &'a [Entity],
    entity_rows: &'a [EntityRow],
    event_rows: &'a [EventRow],
    /// Every admitted relation event in scope, not only the asked ones. Used
    /// for later activity; rendering still filters by the query's relation.
    later_rows: &'a [EventRow],
    candidates: &'a [RejectedCandidate],
    scope: &'a Scope,
    validation: Option<&'a str>,
    /// Preceding manner/cause sentences for the event rows of a `How did ...?`
    /// question, keyed by event id. Context, never an assertion.
    context: &'a BTreeMap<String, ContextBlock>,
    /// Every printed page/quote, checked against the source before rendering.
    proof: ProofReport,
    /// Per-row support: role binding, polarity, attribution, modality.
    support: &'a BTreeMap<String, RowSupport>,
    /// The selected rows' support, collapsed into one gate status.
    support_summary: &'a SupportSummary,
    /// `Unknown` support is fatal for counts, thresholds, state, and first.
    support_fatal: bool,
    /// Unsupported candidates replaced by supported rows for the same slot.
    retries: &'a [Retry],
}

impl Answer<'_> {
    fn support_of(&self, key: &str) -> Option<&RowSupport> {
        self.support.get(key)
    }

    fn support_json(&self, key: &str) -> Json {
        self.support_of(key).map_or(Json::Null, RowSupport::json)
    }

    fn support_gate(&self) -> Option<&'static str> {
        match self.support_summary.status {
            SupportStatus::Unsupported => Some("support failed"),
            SupportStatus::Unknown if self.support_fatal => Some("support unresolved"),
            _ => None,
        }
    }

    fn outcome(&self) -> &'static str {
        if !self.proof.ok() {
            return "refused";
        }
        match self.support_gate() {
            Some("support failed") => "refused",
            Some(_) => "unknown",
            None => "answered",
        }
    }

    fn reason_code(&self) -> &'static str {
        match self.outcome() {
            "answered" => "answered",
            "unknown" => "no_attested_answer",
            _ => "unsupported_request",
        }
    }
}

/// The answer's provenance check. A row that cites a page or a quote the source
/// does not contain is a counterexample; the answer is refused, not downgraded.
#[derive(Debug, Clone, Default)]
struct ProofReport {
    checked: usize,
    failures: Vec<ProofFailure>,
}

#[derive(Debug, Clone)]
struct ProofFailure {
    kind: &'static str,
    id: String,
    page: usize,
    quote: String,
    reason: &'static str,
}

impl ProofReport {
    fn check(
        pages: &[Page],
        entity_rows: &[EntityRow],
        event_rows: &[EventRow],
        later_rows: &[EventRow],
        context: &BTreeMap<String, ContextBlock>,
    ) -> Self {
        let mut report = Self::default();
        let mut seen = BTreeSet::new();
        for row in entity_rows {
            report.record(pages, &mut seen, "entity", &row.id, row.page, &row.quote);
        }
        for row in event_rows.iter().chain(later_rows) {
            report.record(pages, &mut seen, "event", &row.id, row.page, &row.quote);
        }
        for (id, block) in context {
            let Some(page) = event_rows
                .iter()
                .chain(later_rows)
                .find(|row| &row.id == id)
                .map(|row| row.page)
            else {
                continue;
            };
            for line in &block.lines {
                report.record(pages, &mut seen, "context", id, page, line);
            }
            if let Some((_, line)) = &block.origin {
                report.record(pages, &mut seen, "origin", id, page, line);
            }
        }
        report
    }

    fn record(
        &mut self,
        pages: &[Page],
        seen: &mut BTreeSet<(usize, String)>,
        kind: &'static str,
        id: &str,
        page: usize,
        quote: &str,
    ) {
        if !seen.insert((page, quote.to_string())) {
            return;
        }
        self.checked += 1;
        if let Some(reason) = quote_reason(pages, page, quote) {
            self.failures.push(ProofFailure {
                kind,
                id: id.to_string(),
                page,
                quote: quote.to_string(),
                reason,
            });
        }
    }

    fn ok(&self) -> bool {
        self.failures.is_empty()
    }

    fn json(&self) -> Json {
        Json::object(vec![
            (
                "status",
                Json::string(if self.ok() { "ok" } else { "failed" }),
            ),
            ("checked", Json::number(self.checked)),
            (
                "failures",
                Json::Array(
                    self.failures
                        .iter()
                        .map(|failure| {
                            Json::object(vec![
                                ("kind", Json::string(failure.kind)),
                                ("id", Json::string(&failure.id)),
                                ("page", Json::number(failure.page)),
                                ("quote", Json::string(&failure.quote)),
                                ("reason", Json::string(failure.reason)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }

    fn print(&self) {
        if self.ok() {
            println!("proof: ok ({} quotes)", self.checked);
            return;
        }
        println!("proof: failed ({} quotes checked)", self.checked);
        println!("counterexample:");
        for failure in self.failures.iter().take(8) {
            println!(
                "  {} {} — p{}: {} — \"{}\"",
                failure.kind, failure.id, failure.page, failure.reason, failure.quote
            );
        }
        println!("answer refused");
    }
}

/// The support obligation: the source sentence must bind the row's roles,
/// assert the cue rather than negate/report/condition it. This is a checked
/// obligation, not semantic understanding; an unresolved pronoun is `Unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum SupportStatus {
    Supported,
    Unknown,
    Unsupported,
}

#[derive(Debug, Clone)]
struct SupportFailure {
    obligation: &'static str,
    detail: String,
}

#[derive(Debug, Clone)]
struct RowSupport {
    status: SupportStatus,
    failures: Vec<SupportFailure>,
}

impl RowSupport {
    fn supported() -> Self {
        Self {
            status: SupportStatus::Supported,
            failures: Vec::new(),
        }
    }

    fn fail(&mut self, obligation: &'static str, detail: impl Into<String>) {
        self.status = SupportStatus::Unsupported;
        self.failures.push(SupportFailure {
            obligation,
            detail: detail.into(),
        });
    }

    fn unknown(&mut self, obligation: &'static str, detail: impl Into<String>) {
        self.status = self.status.max(SupportStatus::Unknown);
        self.failures.push(SupportFailure {
            obligation,
            detail: detail.into(),
        });
    }

    fn json(&self) -> Json {
        Json::object(vec![
            ("status", Json::string(self.status.label())),
            (
                "failures",
                Json::Array(
                    self.failures
                        .iter()
                        .map(|failure| {
                            Json::object(vec![
                                ("obligation", Json::string(failure.obligation)),
                                ("detail", Json::string(&failure.detail)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }
}

impl SupportStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Supported => "supported",
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
        }
    }
}

#[derive(Debug, Clone)]
struct SupportSummary {
    status: SupportStatus,
    checked: usize,
    failures: Vec<(String, SupportFailure)>,
}

impl SupportSummary {
    fn new(
        support: &BTreeMap<String, RowSupport>,
        entity_rows: &[EntityRow],
        events: &[&EventRow],
    ) -> Self {
        let mut summary = Self {
            status: SupportStatus::Supported,
            checked: 0,
            failures: Vec::new(),
        };
        for row in entity_rows {
            summary.add(
                format!("entity:{}", row.id),
                support.get(&format!("entity:{}", row.id)),
            );
        }
        for row in events {
            summary.add(
                format!("event:{}", row.id),
                support.get(&format!("event:{}", row.id)),
            );
        }
        summary
    }

    fn add(&mut self, key: String, support: Option<&RowSupport>) {
        let Some(support) = support else {
            self.status = SupportStatus::Unsupported;
            self.failures.push((
                key,
                SupportFailure {
                    obligation: "support",
                    detail: "row has no support check".to_string(),
                },
            ));
            return;
        };
        self.checked += 1;
        self.status = self.status.max(support.status);
        for failure in &support.failures {
            self.failures.push((key.clone(), failure.clone()));
        }
    }

    fn json(&self) -> Json {
        Json::object(vec![
            ("status", Json::string(self.status.label())),
            ("checked", Json::number(self.checked)),
            (
                "failures",
                Json::Array(
                    self.failures
                        .iter()
                        .map(|(row, failure)| {
                            Json::object(vec![
                                ("row", Json::string(row)),
                                ("obligation", Json::string(failure.obligation)),
                                ("detail", Json::string(&failure.detail)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }

    fn print(&self) {
        if self.status == SupportStatus::Supported {
            println!("support: ok ({} rows)", self.checked);
            return;
        }
        println!(
            "support: {} ({} rows checked)",
            self.status.label(),
            self.checked
        );
        for (row, failure) in self.failures.iter().take(8) {
            println!("  {row} — {}: {}", failure.obligation, failure.detail);
        }
    }
}

fn retry_rows(
    queries: &[Query],
    rows: &mut Vec<EventRow>,
    support: &BTreeMap<String, RowSupport>,
) -> Vec<Retry> {
    let mut retries = Vec::new();
    for query in queries {
        let Query::Relation(query) = query else {
            continue;
        };
        let mut used = BTreeSet::new();
        let mut targets: Vec<(usize, EventRow, String)> = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            let status = support
                .get(&format!("event:{}", row.id))
                .map(|support| support.status);
            if status == Some(SupportStatus::Supported) {
                continue;
            }
            let Some(slot) = row.roles.get(&query.role) else {
                continue;
            };
            let alternatives: Vec<&EventRow> = rows
                .iter()
                .filter(|alternative| {
                    alternative.id != row.id
                        && alternative.event == row.event
                        && alternative.roles.get(&query.role) == Some(slot)
                        && !used.contains(&alternative.id)
                        && support
                            .get(&format!("event:{}", alternative.id))
                            .is_some_and(|support| support.status == SupportStatus::Supported)
                })
                .collect();
            let alternative = alternatives
                .iter()
                .copied()
                .find(|alternative| alternative.page == row.page)
                .or_else(|| alternatives.first().copied());
            if let Some(alternative) = alternative {
                used.insert(alternative.id.clone());
                let reason = support
                    .get(&format!("event:{}", row.id))
                    .and_then(|support| support.failures.first())
                    .map(|failure| failure.detail.clone())
                    .unwrap_or_default();
                targets.push((index, alternative.clone(), reason));
            }
        }
        let target_indices: BTreeSet<usize> = targets.iter().map(|(index, _, _)| *index).collect();
        let mut sources = BTreeSet::new();
        for (_, alternative, _) in &targets {
            if let Some(index) = rows.iter().position(|row| row.id == alternative.id) {
                sources.insert(index);
            }
        }
        for (index, alternative, reason) in targets {
            let from = rows[index].id.clone();
            let slot = alternative
                .roles
                .get(&query.role)
                .cloned()
                .unwrap_or_default();
            rows[index] = alternative.clone();
            retries.push(Retry {
                from,
                to: alternative.id,
                slot,
                reason,
            });
        }
        for index in sources.into_iter().rev() {
            if !target_indices.contains(&index) {
                rows.remove(index);
            }
        }
    }
    retries
}

fn support_report(
    pages: &[Page],
    entity_rows: &[EntityRow],
    event_rows: &[EventRow],
    later_rows: &[EventRow],
    profile: &Profile,
    entities: &BTreeMap<String, &Entity>,
) -> BTreeMap<String, RowSupport> {
    let mut support = BTreeMap::new();
    for row in entity_rows {
        support.insert(format!("entity:{}", row.id), support_entity(row, entities));
    }
    for row in event_rows.iter().chain(later_rows) {
        let relation = profile
            .relations
            .iter()
            .find(|relation| relation.id == row.event);
        let Some(relation) = relation else {
            let mut check = RowSupport::supported();
            check.fail("relation", format!("undeclared relation `{}`", row.event));
            support.insert(format!("event:{}", row.id), check);
            continue;
        };
        let check = support_event(pages, row, relation, profile, entities);
        support.entry(format!("event:{}", row.id)).or_insert(check);
    }
    support
}

fn support_entity(row: &EntityRow, entities: &BTreeMap<String, &Entity>) -> RowSupport {
    let mut check = RowSupport::supported();
    let Some(entity) = entities.get(&row.id) else {
        check.fail("entity", format!("unknown entity `{}`", row.id));
        return check;
    };
    if !mentions_entity(&row.quote, entity) {
        check.fail(
            "mention",
            format!("entity `{}` is not named in the quote", entity.display),
        );
    }
    check
}

fn support_event(
    pages: &[Page],
    row: &EventRow,
    relation: &Relation,
    profile: &Profile,
    entities: &BTreeMap<String, &Entity>,
) -> RowSupport {
    let mut check = RowSupport::supported();
    let sentence = &row.sentence;
    let clause = clause_containing(sentence, relation, &profile.clause_markers);
    let clause_named = mentioned_entities(&clause, entities);
    let quote_named = mentioned_entities(&row.quote, entities);
    let fragment = starts_with_cue(&row.quote, relation);
    let named = mentioned_entities(sentence, entities);
    let participants = participant_surfaces(entities);
    for (role, id) in &row.roles {
        let Some(entity) = entities.get(id) else {
            check.fail("role", format!("unknown entity `{id}` for `{role}`"));
            continue;
        };
        if mentions_entity(&clause, entity) {
            if let Some(failure) = direction_failure(&clause, relation, profile, role, entity) {
                check.fail("direction", failure);
            }
            continue;
        }
        if fragment && mentions_entity(sentence, entity) {
            continue;
        }
        if !clause_named.is_empty() || (!quote_named.is_empty() && !fragment) {
            let named = clause_named
                .iter()
                .chain(quote_named.iter())
                .map(|entity| entity.display.as_str())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
                .join(", ");
            check.fail(
                "role",
                format!(
                    "`{role}` entity `{}` is outside the event clause; it names {named}",
                    entity.display
                ),
            );
            continue;
        }
        if mentions_entity(sentence, entity) {
            continue;
        }
        let context = pages
            .iter()
            .find(|page| page.number == row.page)
            .map(|page| rheo_reason::context::cause_context(&page.text, sentence, &participants, 2))
            .unwrap_or_default();
        if context.iter().any(|line| mentions_entity(line, entity)) {
            continue;
        }
        if !named.is_empty() && !has_pronoun(sentence, &profile.pronouns) {
            let named = named
                .iter()
                .map(|entity| entity.display.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            check.fail(
                "role",
                format!(
                    "`{role}` entity `{}` is not named; the sentence names {named}",
                    entity.display
                ),
            );
        } else if has_pronoun(sentence, &profile.pronouns) {
            check.unknown(
                "role",
                format!(
                    "`{role}` entity `{}` is bound by an unresolved pronoun",
                    entity.display
                ),
            );
        } else {
            check.unknown(
                "role",
                format!(
                    "`{role}` entity `{}` is not named; no explicit antecedent",
                    entity.display
                ),
            );
        }
    }
    if let Some((cue, marker)) = marker_near(sentence, relation, &profile.negation_cues, 4, 0) {
        check.fail("polarity", format!("cue `{cue}` is negated by `{marker}`"));
    }
    if let Some((_, marker)) = marker_near(sentence, relation, &profile.reported_cues, 8, 3) {
        check.fail(
            "attribution",
            format!("event is reported, not asserted (`{marker}`)"),
        );
    }
    if let Some((_, marker)) = marker_near(sentence, relation, &profile.modal_cues, 12, 0) {
        check.fail(
            "modality",
            format!("event is conditional or future (`{marker}`)"),
        );
    }
    if let Some((_, marker)) = marker_near(sentence, relation, &profile.future_cues, 12, 0) {
        check.fail("modality", format!("event is future (`{marker}`)"));
    }
    if let Some((_, marker)) = marker_near(sentence, relation, &profile.conditional_cues, 12, 0) {
        check.fail("modality", format!("event is conditional (`{marker}`)"));
    }
    check
}

fn direction_failure(
    clause: &str,
    relation: &Relation,
    profile: &Profile,
    role: &str,
    entity: &Entity,
) -> Option<String> {
    if role != "patient" && role != "agent" {
        return None;
    }
    let normalized = normalize(clause);
    let tokens: Vec<&str> = normalized.split_whitespace().collect();
    let (cue_at, cue_len, cue) = cue_position(&tokens, relation)?;
    let position = entity_position(&tokens, entity)?;
    let passive = tokens[..cue_at]
        .iter()
        .any(|token| profile.passive_cues.contains(*token));
    let agent_cue = relation.agent_cues.contains(cue);
    match role {
        "agent" if passive => (position < cue_at + cue_len)
            .then(|| "passive agent appears before the cue".to_string()),
        "agent" if agent_cue => {
            (position > cue_at).then(|| "active agent appears after the cue".to_string())
        }
        "patient" if passive => {
            (position > cue_at).then(|| "passive patient appears after the cue".to_string())
        }
        "patient" if agent_cue => {
            if position > cue_at
                || tokens[..cue_at]
                    .iter()
                    .any(|token| profile.pronouns.contains(*token))
            {
                None
            } else {
                Some("active patient appears before the cue".to_string())
            }
        }
        // An undeclared cue has no direction frame; mention support remains.
        _ => None,
    }
}

fn entity_position(tokens: &[&str], entity: &Entity) -> Option<usize> {
    let mut positions = Vec::new();
    let surfaces = std::iter::once(normalize(&entity.display))
        .chain(entity.aliases.iter().map(|alias| alias.join(" ")));
    for surface in surfaces {
        let parts: Vec<&str> = surface.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        for at in 0..=tokens.len().saturating_sub(parts.len()) {
            if tokens.get(at..at + parts.len()) == Some(parts.as_slice()) {
                positions.push(at);
            }
        }
    }
    positions.into_iter().min()
}

fn clause_containing(sentence: &str, relation: &Relation, markers: &BTreeSet<String>) -> String {
    let mut clauses: Vec<Vec<String>> = vec![Vec::new()];
    for raw in sentence.split_whitespace() {
        let word = normalize(raw);
        if !word.is_empty()
            && markers.contains(&word)
            && clauses.last().is_some_and(|clause| !clause.is_empty())
        {
            clauses.push(Vec::new());
        }
        if !word.is_empty()
            && let Some(clause) = clauses.last_mut()
        {
            clause.push(word);
        }
    }
    for clause in &clauses {
        let text = clause.join(" ");
        let tokens: Vec<&str> = text.split_whitespace().collect();
        if cue_position(&tokens, relation).is_some() {
            return text;
        }
    }
    normalize(sentence)
}

fn starts_with_cue(quote: &str, relation: &Relation) -> bool {
    let quote = normalize(quote);
    let tokens: Vec<&str> = quote.split_whitespace().collect();
    relation.cues.iter().any(|cue| {
        let cue = normalize(cue);
        let parts: Vec<&str> = cue.split_whitespace().collect();
        !parts.is_empty() && tokens.get(..parts.len()) == Some(parts.as_slice())
    })
}

fn mentions_entity(text: &str, entity: &Entity) -> bool {
    let text = normalize(text);
    std::iter::once(normalize(&entity.display))
        .chain(entity.aliases.iter().map(|alias| alias.join(" ")))
        .any(|surface| contains_phrase(&text, &surface))
}

fn contains_phrase(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut start = 0usize;
    while let Some(at) = haystack[start..].find(needle) {
        let at = start + at;
        let end = at + needle.len();
        let left = haystack[..at].chars().next_back();
        let right = haystack[end..].chars().next();
        if left.is_none_or(|ch| !ch.is_alphanumeric())
            && right.is_none_or(|ch| !ch.is_alphanumeric())
        {
            return true;
        }
        start = at + needle.len();
    }
    false
}

fn mentioned_entities<'a>(text: &str, entities: &'a BTreeMap<String, &Entity>) -> Vec<&'a Entity> {
    let text = normalize(text);
    entities
        .values()
        .filter(|entity| mentions_entity(&text, entity))
        .copied()
        .collect()
}

fn participant_surfaces(entities: &BTreeMap<String, &Entity>) -> Vec<String> {
    entities
        .values()
        .flat_map(|entity| {
            std::iter::once(entity.display.clone())
                .chain(entity.aliases.iter().map(|alias| alias.join(" ")))
                .filter(|alias| !alias.trim().is_empty())
        })
        .collect()
}

fn has_pronoun(sentence: &str, pronouns: &BTreeSet<String>) -> bool {
    normalize(sentence)
        .split_whitespace()
        .any(|token| pronouns.contains(token))
}

fn marker_near(
    sentence: &str,
    relation: &Relation,
    markers: &BTreeSet<String>,
    before: usize,
    after: usize,
) -> Option<(String, String)> {
    if markers.is_empty() {
        return None;
    }
    let normalized = normalize(sentence);
    let tokens: Vec<&str> = normalized.split_whitespace().collect();
    let (start, cue_len, cue) = cue_position(&tokens, relation)?;
    let end = start + cue_len;
    for marker in markers {
        if relation.cues.contains(marker) {
            continue;
        }
        let marker_norm = normalize(marker);
        let parts: Vec<&str> = marker_norm.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        let low = start.saturating_sub(before);
        for at in low..start {
            if tokens.get(at..at + parts.len()) == Some(parts.as_slice()) {
                return Some((cue.to_string(), marker.clone()));
            }
            if marker == "n't" && tokens[at].ends_with("n't") {
                return Some((cue.to_string(), marker.clone()));
            }
        }
        for at in end..tokens.len().min(end + after) {
            if tokens.get(at..at + parts.len()) == Some(parts.as_slice()) {
                return Some((cue.to_string(), marker.clone()));
            }
        }
    }
    None
}

fn cue_position<'a>(tokens: &[&str], relation: &'a Relation) -> Option<(usize, usize, &'a str)> {
    for cue in &relation.cues {
        let cue_norm = normalize(cue);
        let parts: Vec<&str> = cue_norm.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        for at in 0..=tokens.len().saturating_sub(parts.len()) {
            if tokens.get(at..at + parts.len()) == Some(parts.as_slice()) {
                return Some((at, parts.len(), cue.as_str()));
            }
        }
    }
    None
}

fn quote_reason(pages: &[Page], number: usize, quote: &str) -> Option<&'static str> {
    if quote.trim().is_empty() {
        return Some("empty quote");
    }
    let Some(page) = pages.iter().find(|page| page.number == number) else {
        return Some("page not found");
    };
    if page.text.contains(quote) {
        return None;
    }
    let needle = collapse_whitespace(quote);
    if !needle.is_empty() && collapse_whitespace(&page.text).contains(&needle) {
        None
    } else {
        Some("quote not on page")
    }
}

#[cfg(test)]
fn quote_on_page(pages: &[Page], number: usize, quote: &str) -> bool {
    quote_reason(pages, number, quote).is_none()
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Run pre-ledger plugins (math first) before any document resolution.
pub(crate) fn pre_resolve(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some(prompt) = crate::agent::prompt(args) else {
        return Ok(None);
    };
    let registry = crate::plugin_host::CliRegistry::load();
    let Some(output) = registry.resolve_pre(&crate::plugin_host::PreContext {
        question: &prompt,
        document: None,
    }) else {
        return Ok(None);
    };
    if args.iter().any(|arg| arg == "--json")
        || crate::agent::prompt(args).is_some_and(|prompt| rheo_host::reflect::wants_json(&prompt))
    {
        println!("{}", output.json);
    } else {
        println!("{}", output.text);
    }
    Ok(Some(ExitCode::from(output.exit)))
}

pub(crate) fn ask_command(args: &[String]) -> Result<ExitCode, String> {
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        print_help();
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(code) = crate::numeric_questions(args)? {
        return Ok(code);
    }
    if let Some(code) = maybe_fix(args)? {
        return Ok(code);
    }
    if args
        .iter()
        .any(|arg| arg == "--discover" || arg == "--overview")
    {
        return Ok(ExitCode::from(ask_discover(args)?));
    }
    if let Some(code) = pre_resolve(args)? {
        return Ok(code);
    }
    if let Some(code) = crate::agent::maybe_run(args)? {
        return Ok(code);
    }
    if let Some(code) = maybe_route_target(args)? {
        return Ok(code);
    }
    let mut options = parse_options(args)?;
    if options.constants.is_some() || options.map_path.is_some() {
        return Ok(ExitCode::from(ask_join(&options)?));
    }
    // A directive in the prompt ("respond in json") is the same as `--json`.
    if options
        .questions
        .iter()
        .any(|question| rheo_host::reflect::wants_json(question))
    {
        options.json = true;
    }
    let mut soft = Vec::new();
    let mut assertions = Vec::new();
    for question in &mut options.questions {
        let (remaining, facts, asserted) = rheo_host::soft::extract_all(question);
        for fact in &facts {
            eprintln!("soft fact: {fact}");
        }
        for fact in &asserted {
            eprintln!("soft fact: {fact}");
        }
        soft.extend(facts);
        assertions.extend(asserted);
        *question = remaining;
    }
    for question in &mut options.questions {
        *question = rheo_host::soft::apply(question, &soft);
    }
    autocorrect_questions(&mut options);
    if !assertions.is_empty() {
        let source = load_document(
            &options.document,
            options.cache_dir.as_deref(),
            options.refresh,
        )
        .ok();
        for question in &mut options.questions {
            let Some(fact) = rheo_host::soft::match_assertion(question, &assertions) else {
                continue;
            };
            if source
                .as_deref()
                .is_some_and(|text| rheo_host::soft::known_or_conflict(text, fact))
            {
                continue;
            }
            print_soft_answer(question, fact, options.json);
            *question = String::new();
        }
    }
    let questions = std::mem::take(&mut options.questions);
    let mut failed = false;
    for question in questions {
        if question.trim().is_empty() {
            continue;
        }
        options.questions = vec![question];
        failed |= ask_one(&options)? != 0;
    }
    Ok(ExitCode::from(u8::from(failed)))
}

pub(crate) fn prompt_has_compaction_target(prompt: &str) -> bool {
    rheo_simplify::classify_intent(prompt) == rheo_simplify::AskIntent::Compact
        && (document_in_question(prompt).is_some()
            || rheo_simplify::target_in_question(prompt).is_some())
}

struct CliEditApplier;

impl rheo_simplify::EditApplier for CliEditApplier {
    fn apply_in_place(
        &self,
        root: &std::path::Path,
        edits: &[plugin_lsp::CodeEdit],
    ) -> Result<Vec<std::path::PathBuf>, String> {
        let mut paths: Vec<std::path::PathBuf> =
            edits.iter().map(|edit| edit.file.clone()).collect();
        paths.sort();
        paths.dedup();
        if paths.is_empty() {
            return Err("no edits to apply".to_string());
        }
        let session = crate::undo::session_id(None);
        let plan = crate::undo::plan_id();
        let mut backup = crate::undo::Backup::capture(root, &session, &plan, &paths, false)?;
        match plugin_lsp::apply_edits_in_place(edits) {
            Ok(written) => {
                if let Err(error) = verify_crate(root) {
                    let _ = backup.restore(root);
                    return Err(format!("{error}; edits restored"));
                }
                backup.finish(root)?;
                Ok(written)
            }
            Err(error) => {
                let _ = backup.restore(root);
                Err(error)
            }
        }
    }
}

/// The compiler is the oracle: an in-place edit is accepted only when the
/// crate's tests still pass. A failure restores the snapshot.
fn verify_crate(root: &std::path::Path) -> Result<(), String> {
    let output = std::process::Command::new("cargo")
        .args(["test", "--quiet"])
        .current_dir(root)
        .output()
        .map_err(|error| format!("cargo test: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let tail = stderr
        .lines()
        .rev()
        .take(8)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n");
    Err(format!("cargo test failed after apply; restored\n{tail}"))
}

struct CliProseRunner;

impl rheo_simplify::ProseRunner for CliProseRunner {
    fn compact_prose(
        &self,
        doc_path: &str,
        rest: &[String],
    ) -> Result<(u8, String, String), String> {
        let rest_flag = |flag: &str| {
            rest.windows(2)
                .find(|pair| pair[0] == flag)
                .map(|pair| pair[1].as_str())
        };
        let cache = rest_flag("--cache-dir").or_else(|| rest_flag("--cache"));
        let refresh = rest.iter().any(|a| a == "--refresh");
        let text_path = if doc_path.to_lowercase().ends_with(".pdf") {
            let text = load_document(doc_path, cache, refresh)?;
            discovery_text(&text, cache)?
        } else {
            doc_path.to_string()
        };
        let reader = reader_binary().ok_or_else(|| {
            "cannot find `rheo-read`; set RHEO_READ_BIN or build the workspace".to_string()
        })?;
        let build_cmd = |json_mode: bool| {
            let mut cmd = Command::new(&reader);
            cmd.arg("--compact").arg("--text").arg(&text_path);
            for flag in ["--chapter", "--pages", "--roster"] {
                if let Some(val) = rest_flag(flag) {
                    cmd.arg(flag).arg(val);
                }
            }
            if let Some(wn) = rest_flag("--wordnet") {
                cmd.arg("--wordnet").arg(wn);
            } else if let Some((wordnet, _)) = find_lexicons() {
                cmd.arg("--wordnet").arg(wordnet);
            }
            if json_mode {
                cmd.arg("--json");
            }
            cmd
        };
        let json_out = build_cmd(true)
            .output()
            .map_err(|error| format!("rheo-read: {error}"))?;
        if !json_out.status.success() && json_out.stdout.is_empty() {
            let stderr = String::from_utf8_lossy(&json_out.stderr);
            return Err(format!("rheo-read --compact failed: {}", stderr.trim()));
        }
        let text_out = build_cmd(false)
            .output()
            .map_err(|error| format!("rheo-read: {error}"))?;
        Ok((
            json_out.status.code().unwrap_or(3) as u8,
            String::from_utf8_lossy(&json_out.stdout).into_owned(),
            String::from_utf8_lossy(&text_out.stdout).into_owned(),
        ))
    }
}

fn maybe_route_target(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some(common) = crate::route::parse_common(args).ok().flatten() else {
        return Ok(None);
    };
    let prompt = if !common.prompts.is_empty() {
        common.prompts.join(" ")
    } else if common.positionals.len() >= 2 {
        common
            .positionals
            .iter()
            .skip(1)
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
    } else if !common.prompt.trim().is_empty() {
        common.prompt.clone()
    } else {
        common.positionals.join(" ")
    };
    let target =
        rheo_simplify::detect_target_kind(common.root.as_deref(), &common.positionals, &prompt);
    let intent = rheo_simplify::classify_intent(&prompt);
    let prose_doc_path = document_in_question(&prompt).map(|(path, _)| path.display().to_string());
    let req = rheo_simplify::SimplifyRequest {
        target,
        intent,
        prompt: &prompt,
        prompts: &common.prompts,
        positionals: &common.positionals,
        rest: &common.rest,
        lsp: common.lsp.as_deref(),
        json: common.json,
        prose_doc_path,
    };
    rheo_simplify::execute(&req, &CliProseRunner, &CliEditApplier)
}

/// A project prompt with a repair keyword is a repair request, not a document
/// question. `ask` only classifies; `fix` is the single parser for repair
/// options and reproduction discovery.
fn maybe_fix(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some(prompt) = repair_prompt(args) else {
        return Ok(None);
    };
    if !matches!(
        crate::route::classify(&prompt),
        crate::route::Request::Repair { .. }
    ) {
        return Ok(None);
    }
    Ok(Some(crate::fix::fix_command(args)?))
}

fn repair_prompt(args: &[String]) -> Option<String> {
    let common = crate::route::parse_common(args).ok().flatten()?;
    if !common.rest.is_empty() {
        return None;
    }
    (!common.prompt.trim().is_empty()).then_some(common.prompt)
}

/// A join question compares the document to code. The explicit
/// `--constants`/`--map` flags are the gate; without them this is a normal ask.
fn is_join_question(prompt: &str) -> bool {
    let lower = prompt.to_lowercase();
    let compares = [
        "match",
        "matches",
        "agree",
        "agrees",
        "consistent",
        "compare",
        "contradict",
        "check against",
    ]
    .iter()
    .any(|cue| lower.contains(cue));
    let code =
        lower.contains("code") || lower.contains("constant") || lower.contains("implementation");
    compares && code
}

/// Answer a join question through the shared join law.
fn ask_join(options: &Options) -> Result<u8, String> {
    let constants = options
        .constants
        .as_deref()
        .ok_or_else(|| "`--constants` is required with `--map`".to_string())?;
    let map = options
        .map_path
        .as_deref()
        .ok_or_else(|| "`--map` is required with `--constants`".to_string())?;
    if !is_join_question(options.question()) {
        return Err(
            "`--constants`/`--map` apply to a join question, e.g. \"does the document match the code?\""
                .to_string(),
        );
    }
    if options.document.to_lowercase().ends_with(".pdf") {
        return Err(
            "join needs extracted text; run `rheo-llm pdf` first or pass the .txt".to_string(),
        );
    }
    let (report, _text, _source) = rheo_simplify::join::join_files(
        std::path::Path::new(&options.document),
        std::path::Path::new(constants),
        std::path::Path::new(map),
    )?;
    if options.json {
        let value = report.to_json(&options.document, constants, map);
        println!(
            "{}",
            serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
        );
    } else {
        print!("{}", report.format_text(&options.document, constants));
    }
    Ok(report.exit_code())
}

fn ask_one(options: &Options) -> Result<u8, String> {
    if options.retract.is_some() || options.query_atom.is_some() {
        return ask_discover(&discovery_args(options));
    }
    if options.scope_tag.is_some() {
        return ask_scope_tag(options);
    }
    if options.any || options.all {
        return ask_discover(&discovery_args(options));
    }
    if Path::new(&options.document)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("rhl"))
    {
        return ask_claims(options);
    }
    // A claims question names the claims ledger, not a profile or a ledger of
    // mentions. `what does it say about X` is a mention query and is not this.
    // Compaction prompts on prose documents (`compact ... essential claims`)
    // belong to prose compaction, not the `.rhl`-only claims guard.
    if rheo_simplify::classify_intent(options.question()) != rheo_simplify::AskIntent::Compact
        && matches!(
            parse_claims_intent(options.question()),
            Ok(ClaimsIntent::All)
        )
    {
        return Ok(refuse(
            options,
            "claims need a `.rhl` ledger: ask <book.rhl> \"<claim question>\" --lexicon <file.lex>",
        ));
    }
    // A multi-sentence prompt answers its last interrogative. The general
    // reader owns that rule; the profile plan reads one question.
    if options.what_if.is_some()
        || options.suggest
        || looks_counterfactual(options.question())
        || rheo_reason::whatif_shape::positive_conditional(options.question()).is_some()
        || looks_optimization(options.question())
        || (options.as_of.is_none() && has_multiple_sentences(options.question()))
    {
        return ask_discover(&discovery_args(options));
    }
    let text = load_document(
        &options.document,
        options.cache_dir.as_deref(),
        options.refresh,
    )?;
    let pages = parse_pages(&text);
    if pages.is_empty() {
        return Err(format!("{}: no text pages", options.document));
    }
    let full_text = pages
        .iter()
        .map(|page| page.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let title = full_text
        .chars()
        .take(6000)
        .collect::<String>()
        .to_lowercase();
    // Structure scopes are a discovery feature; a profile that matched still
    // routes here when a chapter, section, page range, or comparison is asked
    // for — including when the scope is only in the question.
    if options.as_of.is_some()
        && (options.chapter.is_some() || options.section.is_some() || options.pages.is_some())
    {
        return Err("`--as-of` with a chapter, section, or page-range flag is not supported; use a page cue".to_string());
    }
    if options.chapter.is_some()
        || options.section.is_some()
        || options.pages.is_some()
        || asks_scoped(options.question())
        || asks_about(options.question())
        || asks_how_to(options.question())
    {
        return ask_discover(&discovery_args(options));
    }
    let Some(profile) = load_profile(options.profile.as_deref(), &title)? else {
        if options.as_of.is_some() {
            return Err("`--as-of` requires a profile with a state relation".to_string());
        }
        if let Some(code) = answer_conjoined(options)? {
            return Ok(code);
        }
        eprintln!("no profile matched; using discovery");
        return ask_discover(&discovery_args(options));
    };
    let entities = load_entities(&profile.entities)?;
    if entities.is_empty() {
        return Err(format!("{}: no entities", profile.entities.display()));
    }
    let entity_map: BTreeMap<String, &Entity> = entities
        .iter()
        .map(|entity| (entity.id.clone(), entity))
        .collect();
    let alias_index = build_aliases(&entities);

    let scenes = profile
        .scopes
        .as_ref()
        .map(|path| load_scenes(path))
        .transpose()?;
    let last_page = pages.iter().map(|page| page.number).max().unwrap_or(1);
    // A page cue in the question is the same scope shape as `--through-page`,
    // but an interval. A flag is the override.
    let (start_page, end_page) = match page_cue(options.question(), last_page) {
        Some((start, end)) if options.through_page.is_none() => {
            if start == 0 || end > last_page || start > end {
                return Err(format!(
                    "page scope p{start}–p{end} is outside the document (1–{last_page})"
                ));
            }
            (start, end)
        }
        _ => (
            1,
            determine_end_page(options, scenes.as_deref(), last_page)?,
        ),
    };
    let end_scope = scenes
        .as_deref()
        .and_then(|scenes| scene_for_page(scenes, end_page))
        .map(|scene| scene.id.clone());

    if let Some(page) = options.as_of {
        if page > last_page {
            return Err(format!(
                "`--as-of {page}` is beyond the document's last page {last_page}"
            ));
        }
        if !profile.relations.iter().any(|relation| relation.state) {
            return Err("`--as-of` requires a profile with a state relation".to_string());
        }
    }
    let queries = match parse_plan(&profile, options.question(), &alias_index, &entities) {
        Ok(queries) => queries,
        Err(refusal) if refusal.fallback => {
            if let Some(code) = answer_conjoined(options)? {
                return Ok(code);
            }
            return ask_discover(&discovery_args(options));
        }
        Err(refusal) if refusal.unknown => {
            if let Some(code) = answer_conjoined(options)? {
                return Ok(code);
            }
            return Ok(unknown(options, &refusal.message));
        }
        Err(refusal) => {
            if let Some(code) = answer_conjoined(options)? {
                return Ok(code);
            }
            return Ok(refuse(options, &refusal.message));
        }
    };
    if options.as_of.is_some()
        && !queries.iter().any(|query| match query {
            Query::Relation(query) => profile
                .relations
                .iter()
                .any(|relation| relation.id == query.relation && relation.state),
            Query::Entities => false,
        })
    {
        return Err("`--as-of` requires a state question (alive/dead)".to_string());
    }
    let wants_entities = queries.iter().any(|query| matches!(query, Query::Entities));
    let event_types: Vec<String> = queries
        .iter()
        .filter_map(|query| match query {
            Query::Relation(query) => Some(query.relation.clone()),
            Query::Entities => None,
        })
        .collect();

    let mut event_rows = Vec::new();
    let mut later_rows = Vec::new();
    let mut refused: Vec<RejectedCandidate> = Vec::new();
    let mut out_of_scope = 0usize;
    if !event_types.is_empty() {
        let events_path = profile
            .events
            .as_ref()
            .ok_or_else(|| format!("profile `{}` has no event table", profile.title))?;
        let attestations = load_events(events_path, profile.roles.as_ref(), &entity_map)?;
        for event in &event_types {
            if !attestations
                .iter()
                .any(|attestation| &attestation.event == event)
            {
                return Err(format!(
                    "profile `{}` has no attestations for event `{event}`",
                    profile.title
                ));
            }
        }
        let verified = verify_events(&pages, &attestations, &entity_map, &profile.relations)?;
        let mut candidates = Vec::new();
        for event in &verified {
            candidates.push(Candidate {
                id: event.id.clone(),
                event: event.event.clone(),
                display: event.display.clone(),
                page: event.page,
                sentence: event.sentence.clone(),
                source: CandidateSource::Attestation,
                evidence: event.quote.clone(),
            });
        }
        let verified_candidates = candidates.clone();
        candidates.extend(event_candidates(
            &pages,
            &alias_index,
            &entity_map,
            &profile.relations,
            &event_types,
        ));
        let (admitted, refused_candidates, scope_refused) = gate_events(
            candidates,
            &attestations,
            scenes.as_deref(),
            end_page,
            &event_types,
        );
        let all_event_types: Vec<String> = profile
            .relations
            .iter()
            .map(|relation| relation.id.clone())
            .collect();
        let (all_admitted, _, _) = gate_events(
            verified_candidates,
            &attestations,
            scenes.as_deref(),
            end_page,
            &all_event_types,
        );
        event_rows = admitted;
        later_rows = all_admitted;
        refused = refused_candidates;
        out_of_scope = scope_refused;
    }

    let limit = options.limit.unwrap_or(profile.limit);
    if limit == 0 {
        return Err("`--limit` requires a positive number".to_string());
    }
    let tokens = tokens(&full_text);
    let counts = mention_counts(&tokens, &alias_index);
    let mut all_entity_rows: Vec<EntityRow> = counts
        .iter()
        .filter_map(|(id, count)| {
            let entity = entity_map.get(id)?;
            let (page, quote) = first_mention(&pages, entity)?;
            Some(EntityRow {
                id: id.clone(),
                display: entity.display.clone(),
                mentions: *count,
                page,
                quote,
            })
        })
        .collect();
    all_entity_rows.sort_by(|left, right| {
        right
            .mentions
            .cmp(&left.mentions)
            .then_with(|| left.display.cmp(&right.display))
    });
    let entity_rows = if wants_entities {
        &all_entity_rows[..limit.min(all_entity_rows.len())]
    } else {
        &[]
    };

    let scope = Scope {
        start_page,
        end_page,
        end_scope,
        admitted: event_rows.len(),
        refused: refused.len(),
        out_of_scope,
    };
    // A relation with no agent role cannot bind an active subject. If that
    // subject is not a patient of any attested event either, the profile has
    // read the wrong role: `Stilgar killed` is the agent of a kill, not the
    // patient of a death. The general reader may read it.
    let misread = queries.iter().any(|query| match query {
        Query::Relation(query) => {
            let Some((role, entity)) = &query.filter else {
                return false;
            };
            let has_agent = profile
                .relations
                .iter()
                .find(|relation| relation.id == query.relation)
                .is_some_and(|relation| relation.roles.iter().any(|role| role == "agent"));
            let is_patient = event_rows
                .iter()
                .any(|row| row.event == query.relation && row.roles.get("patient") == Some(entity));
            role == "patient" && !has_agent && !is_patient
        }
        Query::Entities => false,
    });
    if misread {
        return ask_discover(&discovery_args(options));
    }
    let against = options
        .against
        .as_ref()
        .map(PathBuf::from)
        .or_else(|| profile.narrative.clone());
    let validation = if let Some(path) = against {
        validate_narrative(
            &path,
            &all_entity_rows,
            &entities,
            &entity_map,
            profile.events.as_deref(),
            profile.roles.as_ref(),
            &event_rows,
            scenes.as_deref(),
            &scope,
            &queries,
        )?;
        Some("ok".to_string())
    } else {
        None
    };
    if let Some(path) = &options.cert {
        // The profile ledger is its events.tsv/roles.tsv, not the pattern
        // candidates; the certificate records the curated observed facts.
        let attestations = match &profile.events {
            Some(events) => load_events(events, profile.roles.as_ref(), &entity_map)?,
            None => Vec::new(),
        };
        let facts = attestations.iter().map(|attestation| reader_cert::Fact {
            id: attestation.id.clone(),
            kind: attestation.event.clone(),
            page: attestation.page,
            roles: attestation.roles.clone(),
            quote: attestation.quote.clone(),
        });
        let entities = entities
            .iter()
            .map(|entity| (entity.id.clone(), entity.display.clone()));
        let certificate = reader_cert::Certificate::new(&text, "profile", entities, facts);
        certificate.write(Path::new(path))?;
    }
    // A `How did ...?` question asks for manner, not only the event. Project the
    // preceding same-paragraph sentences that name a participant or a causal
    // connective; the event row stays the only assertion.
    let context = if asks_manner(options.question()) {
        let known: Vec<(String, String)> = entities
            .iter()
            .flat_map(|entity| {
                std::iter::once((entity.display.clone(), entity.display.clone())).chain(
                    entity
                        .aliases
                        .iter()
                        .map(|alias| (alias.join(" "), entity.display.clone())),
                )
            })
            .filter(|(surface, _)| !surface.trim().is_empty())
            .collect();
        let mut map: BTreeMap<String, ContextBlock> = BTreeMap::new();
        for row in &event_rows {
            if map.contains_key(&row.id) {
                continue;
            }
            let Some(page) = pages.iter().find(|page| page.number == row.page) else {
                continue;
            };
            let participants: Vec<String> = row
                .roles
                .values()
                .map(|id| entity_display(&entities, id))
                .collect();
            let lines =
                rheo_reason::context::cause_context(&page.text, &row.quote, &participants, 2);
            let origin = rheo_reason::context::origin(&lines, &known, &participants);
            if !lines.is_empty() || origin.is_some() {
                map.insert(row.id.clone(), ContextBlock { lines, origin });
            }
        }
        map
    } else {
        BTreeMap::new()
    };
    let proof = ProofReport::check(&pages, entity_rows, &event_rows, &later_rows, &context);
    let mut support = support_report(
        &pages,
        entity_rows,
        &event_rows,
        &later_rows,
        &profile,
        &entity_map,
    );
    let retries = retry_rows(&queries, &mut event_rows, &support);
    if !retries.is_empty() {
        support = support_report(
            &pages,
            entity_rows,
            &event_rows,
            &later_rows,
            &profile,
            &entity_map,
        );
    }
    later_rows.retain(|row| {
        support
            .get(&format!("event:{}", row.id))
            .is_some_and(|support| support.status == SupportStatus::Supported)
    });
    let state_set: BTreeSet<String> = profile
        .relations
        .iter()
        .filter(|relation| relation.state)
        .map(|relation| relation.id.clone())
        .collect();
    let first = asks_first(options.question());
    let relation_queries: Vec<&RelationQuery> = queries
        .iter()
        .filter_map(|query| match query {
            Query::Relation(query) => Some(query),
            Query::Entities => None,
        })
        .collect();
    let has_entities = queries.iter().any(|query| matches!(query, Query::Entities));
    let counted = options.question().to_lowercase().contains("how many")
        && relation_queries.len() == 1
        && !has_entities;
    let threshold = threshold_cue(options.question());
    let selected_events: Vec<&EventRow> = relation_queries
        .iter()
        .flat_map(|query| {
            narrow_first(
                selected_query(
                    &event_rows,
                    &later_rows,
                    query,
                    &scope,
                    options.as_of,
                    &state_set,
                ),
                first,
            )
            .0
        })
        .collect();
    let support_summary = SupportSummary::new(&support, entity_rows, &selected_events);
    let support_fatal = counted || threshold.is_some() || options.as_of.is_some() || first;
    let answer = Answer {
        options,
        queries: &queries,
        profile: &profile,
        entities: &entities,
        entity_rows,
        event_rows: &event_rows,
        later_rows: &later_rows,
        candidates: &refused,
        scope: &scope,
        validation: validation.as_deref(),
        context: &context,
        proof,
        support: &support,
        support_summary: &support_summary,
        support_fatal,
        retries: &retries,
    };
    if let Some(path) = &options.answer_cert {
        write_answer_cert(&answer, &text, Path::new(path))?;
    }
    // The proof gate runs on every answer: no row leaves without its source.
    let gate_failed = !answer.proof.ok() || answer.support_gate().is_some();
    let test = if gate_failed {
        Ok(())
    } else {
        answer_test(&answer)
    };
    if options.json {
        print_json(&answer);
    } else {
        print_text(&answer);
    }
    if gate_failed {
        return Ok(1);
    }
    let spec = options.test.as_deref().unwrap_or_default();
    if !spec.is_empty() && spec != "proof" && spec != "support" {
        match test {
            Ok(()) => eprintln!("test: ok ({spec})"),
            Err(error) => {
                eprintln!("test: failed ({spec}): {error}");
                return Ok(1);
            }
        }
    }
    Ok(0)
}

/// One sentence may ask two questions (`How did X die and who killed X?`).
/// Split at ` and ` / ` then ` only when the next word opens a new question;
/// a coordinated noun phrase (`X and Y`) stays one question.
fn split_conjoined_questions(question: &str) -> Vec<String> {
    const OPENERS: &[&str] = &[
        "who", "whom", "whose", "what", "which", "how", "when", "where", "why", "did", "does",
        "do", "is", "are", "was", "were", "can", "could", "would", "should", "will", "shall",
        "has", "have", "had",
    ];
    let lower = question.to_ascii_lowercase();
    for marker in [" and ", " then "] {
        let mut search = 0usize;
        while let Some(at) = lower[search..].find(marker) {
            let split = search + at;
            let after = &lower[split + marker.len()..];
            let opener = after
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_matches(|ch: char| !ch.is_alphanumeric());
            if OPENERS.contains(&opener) {
                let left = question[..split].trim();
                let right = question[split + marker.len()..].trim();
                if !left.is_empty() && !right.is_empty() {
                    let mut parts = split_conjoined_questions(left);
                    parts.extend(split_conjoined_questions(right));
                    return parts;
                }
            }
            search = split + marker.len();
        }
    }
    vec![question.trim().to_string()]
}

/// `in Dune` names the document, not an entity: strip a trailing capitalised
/// word that is a token of the document's filename stem.
fn strip_document_title(question: &str, document: &str) -> String {
    let stem = Path::new(document)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("");
    let title_tokens: BTreeSet<String> = stem
        .split(|ch: char| !ch.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|token| token.len() >= 3)
        .collect();
    let mut out = question.to_string();
    for token in title_tokens {
        let needle = format!(" in {token}");
        let lower = out.to_ascii_lowercase();
        if let Some(at) = lower.rfind(&needle) {
            // Only when the question spells it capitalised (a title, not a word).
            let original = &out[at + 4..at + 4 + token.len()];
            if original.chars().next().is_some_and(char::is_uppercase) {
                out = format!("{}{}", out[..at].trim_end(), &out[at + needle.len()..]);
            }
        }
    }
    out.trim().to_string()
}

/// Answer each part of a conjoined question when the whole one cannot be
/// planned. `None` when the prompt is a single question.
fn answer_conjoined(options: &Options) -> Result<Option<u8>, String> {
    let parts = split_conjoined_questions(options.question());
    if parts.len() <= 1 {
        return Ok(None);
    }
    let mut failed = 0u8;
    for part in parts {
        let mut sub = options.clone();
        sub.questions = vec![part];
        failed |= ask_one(&sub)?;
    }
    Ok(Some(failed))
}

fn asks_manner(question: &str) -> bool {
    let lower = question.trim_start().to_lowercase();
    [
        "how did ",
        "how was ",
        "how were ",
        "how does ",
        "how do ",
        "in what way ",
        "by what ",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let Some(common) = crate::route::parse_common(args)? else {
        return Err("`ask` requires a document; see --help".to_string());
    };
    let mut document: Option<String> = None;
    let mut prompt_document: Option<PathBuf> = None;
    let mut words: Vec<String> = Vec::new();
    let mut questions: Vec<String> = Vec::new();
    let mut profile: Option<String> = None;
    let mut limit: Option<usize> = None;
    let mut json = common.json;
    let mut explain = false;
    let mut why = false;
    let mut refresh = false;
    let mut cache_dir: Option<String> = None;
    let mut lexicon: Option<String> = None;
    let mut through_page: Option<usize> = None;
    let mut through_scope: Option<String> = None;
    let mut as_of: Option<usize> = None;
    let mut chapter: Option<usize> = None;
    let mut section: Option<String> = None;
    let mut pages: Option<String> = None;
    let mut against: Option<String> = None;
    let mut cert: Option<String> = None;
    let mut what_if: Option<String> = None;
    let mut suggest = false;
    let mut any = false;
    let mut all = false;
    let mut roster: Option<String> = None;
    let mut states: Option<String> = None;
    let mut scope_tag: Option<String> = None;
    let mut retract: Option<String> = None;
    let mut query_atom: Option<String> = None;
    let mut test: Option<String> = None;
    let mut answer_cert: Option<String> = None;
    let mut constants: Option<String> = None;
    let mut map_path: Option<String> = None;
    let mut top: Option<usize> = None;
    let rest = &common.rest;
    let mut index = 0usize;
    while index < rest.len() {
        match rest[index].as_str() {
            "--profile" => {
                profile = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--profile` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--limit" => {
                let value = rest
                    .get(index + 1)
                    .ok_or_else(|| "`--limit` requires a number".to_string())?;
                let parsed: usize = value
                    .parse()
                    .map_err(|_| "`--limit` requires a positive number".to_string())?;
                if parsed == 0 {
                    return Err("`--limit` requires a positive number".to_string());
                }
                limit = Some(parsed);
                index += 2;
            }
            "--cache-dir" => {
                cache_dir = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--cache-dir` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--constants" => {
                constants = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--constants` requires a Rust source".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--map" => {
                map_path = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--map` requires a term<TAB>SYMBOL file".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--lexicon" => {
                lexicon = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--lexicon` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--through-page" => {
                let value = rest
                    .get(index + 1)
                    .ok_or_else(|| "`--through-page` requires a page number".to_string())?;
                let parsed: usize = value
                    .parse()
                    .map_err(|_| "`--through-page` requires a positive number".to_string())?;
                if parsed == 0 {
                    return Err("`--through-page` requires a positive number".to_string());
                }
                through_page = Some(parsed);
                index += 2;
            }
            "--as-of" => {
                let value = rest
                    .get(index + 1)
                    .ok_or_else(|| "`--as-of` requires a page number".to_string())?;
                let parsed: usize = value
                    .parse()
                    .map_err(|_| "`--as-of` requires a positive number".to_string())?;
                if parsed == 0 {
                    return Err("`--as-of` requires a positive number".to_string());
                }
                as_of = Some(parsed);
                index += 2;
            }
            "--chapter" => {
                let value = rest
                    .get(index + 1)
                    .ok_or_else(|| "`--chapter` requires a number".to_string())?;
                chapter = Some(
                    value
                        .parse()
                        .map_err(|_| "`--chapter` requires a number".to_string())?,
                );
                index += 2;
            }
            "--section" => {
                section = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--section` requires a number".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--pages" => {
                pages = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--pages` requires A-B".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--through-scope" => {
                through_scope = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--through-scope` requires a scope id".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--against" => {
                against = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--against` requires a narrative .rhl".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--cert" => {
                cert = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--cert` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--test" => {
                test = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--test` requires `proof` or a JSON file".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--answer-cert" => {
                answer_cert = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--answer-cert` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--what-if" => {
                what_if = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--what-if` requires `<id>=false` or `auto`".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--top" => {
                let value = rest
                    .get(index + 1)
                    .ok_or_else(|| "`--top` requires a number".to_string())?;
                let parsed: usize = value
                    .parse()
                    .map_err(|_| "`--top` requires a positive number".to_string())?;
                if parsed == 0 {
                    return Err("`--top` requires a positive number".to_string());
                }
                top = Some(parsed);
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--explain" => {
                explain = true;
                index += 1;
            }
            "--why" => {
                why = true;
                index += 1;
            }
            "--refresh" => {
                refresh = true;
                index += 1;
            }
            "--suggest" => {
                suggest = true;
                index += 1;
            }
            "--retract" => {
                retract = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--retract` requires a ground atom".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--query-atom" => {
                query_atom = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--query-atom` requires a ground atom".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--scope-tag" => {
                scope_tag = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--scope-tag` requires a library entry name".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--roster" => {
                roster = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--roster` requires a TSV".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--states" => {
                states = Some(
                    rest.get(index + 1)
                        .ok_or_else(|| "`--states` requires a TSV".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--any" => {
                any = true;
                index += 1;
            }
            "--all" => {
                all = true;
                index += 1;
            }
            "-p" | "--question" => {
                let question = rest
                    .get(index + 1)
                    .ok_or_else(|| "`-p` requires a question".to_string())?
                    .clone();
                if let Some((path, cleaned)) = document_in_question(&question) {
                    prompt_document.get_or_insert(path);
                    questions.push(cleaned);
                } else {
                    questions.push(question);
                }
                index += 2;
            }
            "--" => {
                for value in rest.iter().skip(index + 1) {
                    if document.is_none()
                        && let Some((path, cleaned)) = document_in_question(value)
                        && !cleaned.is_empty()
                    {
                        prompt_document.get_or_insert(path);
                        questions.push(cleaned);
                        continue;
                    }
                    push_positional(&mut document, &mut words, value)?;
                }
                break;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if document.is_none()
                    && let Some((path, cleaned)) = document_in_question(value)
                    && !cleaned.is_empty()
                {
                    prompt_document.get_or_insert(path);
                    questions.push(cleaned);
                } else {
                    push_positional(&mut document, &mut words, value)?;
                }
                index += 1;
            }
        }
    }
    for question in common.prompts {
        if let Some((path, cleaned)) = document_in_question(&question) {
            prompt_document.get_or_insert(path);
            questions.push(cleaned);
        } else {
            questions.push(question);
        }
    }
    for value in &common.positionals {
        if document.is_none()
            && let Some((path, cleaned)) = document_in_question(value)
            && !cleaned.is_empty()
        {
            prompt_document.get_or_insert(path);
            questions.push(cleaned);
        } else {
            push_positional(&mut document, &mut words, value)?;
        }
    }
    if through_page.is_some() && through_scope.is_some() {
        return Err("`--through-page` and `--through-scope` are mutually exclusive".to_string());
    }
    if let Some(first) = document.as_ref()
        && prompt_document.is_none()
        && !Path::new(first).is_file()
        && !Path::new(first).is_dir()
        && !first.contains('*')
        && !first.contains('?')
        && crate::library::scope_paths(first).is_err()
        && crate::library::has_books()
    {
        let shifted = document.take().expect("document");
        words.insert(0, shifted);
    }
    if !words.is_empty() {
        questions.insert(0, words.join(" "));
    }
    for question in &mut questions {
        if let Some(cleaned) = strip_suggest_intent(question) {
            suggest = true;
            *question = cleaned;
        }
    }
    let document = if let Some(tag) = &scope_tag {
        tag.clone()
    } else {
        match document.or_else(|| prompt_document.map(|path| path.display().to_string())) {
            Some(doc) => doc,
            None if crate::library::has_books() => {
                let hint_q = questions.first().map(String::as_str).unwrap_or("");
                crate::library::resolve_for_question(
                    hint_q,
                    top.unwrap_or(5),
                    cache_dir.as_deref(),
                )?
            }
            None => return Err("`ask` requires a document; see --help".to_string()),
        }
    };
    // Smart source defaults: a glob or a library entry is a scope; a folder is
    // a scope only when the question carries an explicit `any`/`all` quantifier.
    let is_glob = document.contains('*') || document.contains('?');
    let is_dir = Path::new(&document).is_dir();
    let library_tag = !Path::new(&document).is_file()
        && !is_dir
        && !is_glob
        && crate::library::scope_paths(&document).is_ok();
    if library_tag && scope_tag.is_none() {
        scope_tag = Some(document.clone());
    }
    if (is_glob || scope_tag.is_some()) && !any && !all {
        any = true;
    }
    if (is_dir || is_glob || library_tag || scope_tag.is_some())
        && let Some(question) = questions.first().cloned()
        && let Some((all_quantifier, cleaned)) = inferred_quantifier(&question, Some(&document))
    {
        all = all_quantifier;
        any = !all_quantifier;
        questions[0] = cleaned;
    }

    // `ask <folder> "q"` scores the folder's documents with the same pipeline
    // as the global library; the winner is still the only document loaded.
    // A scope query keeps the whole folder; the reader folds every member.
    let document = if !any && !all && is_dir && scope_tag.is_none() {
        let hint_q = questions.first().map(String::as_str).unwrap_or("");
        crate::library::resolve_folder(
            Path::new(&document),
            hint_q,
            top.unwrap_or(5),
            cache_dir.as_deref(),
            refresh,
        )?
    } else {
        document
    };
    if !suggest
        && query_atom.is_none()
        && questions.iter().all(|question| question.trim().is_empty())
    {
        return Err("`ask` requires a question; see --help".to_string());
    }
    if suggest && questions.is_empty() {
        questions.push(String::new());
    }
    if query_atom.is_some() && questions.is_empty() {
        questions.push(query_atom.clone().unwrap_or_default());
    }
    Ok(Options {
        document,
        questions,
        profile,
        limit,
        json,
        explain,
        why,
        refresh,
        cache_dir,
        lexicon,
        through_page,
        through_scope,
        as_of,
        chapter,
        section,
        pages,
        against,
        cert,
        what_if,
        suggest,
        any,
        all,
        roster,
        states,
        scope_tag,
        retract,
        query_atom,
        test,
        answer_cert,
        constants,
        map_path,
    })
}

/// A leading `does any`/`do all` names the scope quantifier; the rest is the
/// per-document question. A trailing `of the <scope>` / `in the <scope>` is
/// the source the positional already names.
fn inferred_quantifier(question: &str, scope: Option<&str>) -> Option<(bool, String)> {
    let trimmed = question.trim();
    let lower = trimmed.to_ascii_lowercase();
    let all_prefixes = [
        "do all ",
        "does all ",
        "are all ",
        "is every ",
        "does every ",
        "do every ",
        "are every ",
    ];
    let any_prefixes = [
        "does any ",
        "do any ",
        "is there any ",
        "are there any ",
        "is any ",
        "are any ",
        "does either ",
        "do either ",
    ];
    let (all, prefix) = all_prefixes
        .iter()
        .find_map(|prefix| lower.starts_with(prefix).then_some((true, *prefix)))
        .or_else(|| {
            any_prefixes
                .iter()
                .find_map(|prefix| lower.starts_with(prefix).then_some((false, *prefix)))
        })?;
    let rest = trimmed[prefix.len()..].trim_start();
    let rest = strip_scope_phrase(rest, scope).unwrap_or(rest);
    Some((all, rest.to_string()))
}

fn strip_scope_phrase<'a>(rest: &'a str, scope: Option<&str>) -> Option<&'a str> {
    let scope = scope?;
    if scope.contains('/') || scope.contains('\\') {
        return None;
    }
    let lower = rest.to_ascii_lowercase();
    for cue in [
        format!("of the {scope} "),
        format!("of {scope} "),
        format!("in the {scope} "),
        format!("in {scope} "),
    ] {
        if lower.starts_with(&cue) {
            return Some(rest[cue.len()..].trim_start());
        }
    }
    None
}

fn ask_scope_tag(options: &Options) -> Result<u8, String> {
    if options.test.is_some() {
        return Err(
            "`--test` applies to profile-ledger answers; scope answers do not carry it yet"
                .to_string(),
        );
    }
    if options.any && options.all {
        return Err("a scope query cannot be both `--any` and `--all`".to_string());
    }
    let quantifier = if options.all { "all" } else { "any" };
    let tag = options.scope_tag.as_deref().expect("scope tag");
    let paths = crate::library::scope_paths(tag)?;
    let reader = reader_binary().ok_or_else(|| {
        "cannot find `rheo-read`; set RHEO_READ_BIN or build the workspace".to_string()
    })?;
    let mut command = Command::new(reader);
    command
        .arg("--ask")
        .arg("--question")
        .arg(options.question());
    for path in &paths {
        command.arg("--scope-text").arg(path);
    }
    command.arg(if quantifier == "all" {
        "--all"
    } else {
        "--any"
    });
    if let Some(roster) = &options.roster {
        command.arg("--roster").arg(roster);
    }
    if let Some(states) = &options.states {
        command.arg("--states").arg(states);
    }
    if options.json {
        command.arg("--json");
    }
    if options.explain {
        command.arg("--explain");
    }
    if options.why {
        command.arg("--why");
    }
    if let Some(cache) = &options.cache_dir {
        command.arg("--cache").arg(cache);
    }
    match find_lexicons() {
        Some((wordnet, verbnet)) => {
            command.arg("--wordnet").arg(wordnet);
            if let Some(verbnet) = verbnet {
                command.arg("--verbnet").arg(verbnet);
            }
        }
        None => return Err("no WordNet found; set RHEO_LEXICONS".to_string()),
    }
    let output = command
        .output()
        .map_err(|error| format!("rheo-read: {error}"))?;
    std::io::stdout()
        .write_all(&output.stdout)
        .map_err(|error| format!("stdout: {error}"))?;
    std::io::stderr()
        .write_all(&output.stderr)
        .map_err(|error| format!("stderr: {error}"))?;
    Ok(output.status.code().unwrap_or(3) as u8)
}

/// A counterfactual prompt must go to the discovery reader; the profile plan
/// answers one declarative question and cannot retract a row.
/// A single-sentence algebraic/capacity optimization or unit conversion routes
/// straight to the general reader rather than a narrative profile.
fn looks_optimization(question: &str) -> bool {
    let lower = question.to_lowercase();
    let has_digit = lower.chars().any(|ch| ch.is_ascii_digit());
    if !has_digit {
        return false;
    }
    lower.starts_with("maximize ")
        || lower.starts_with("minimize ")
        || lower.starts_with("maximise ")
        || lower.starts_with("minimise ")
        || lower.starts_with("convert ")
        || (lower.contains("how many ") && lower.contains(" can "))
        || lower.contains("allocate ")
        || lower.contains("cheapest ")
}

fn looks_counterfactual(question: &str) -> bool {
    rheo_reason::whatif_shape::split_counterfactual(question).is_some()
}

fn push_positional(
    document: &mut Option<String>,
    question: &mut Vec<String>,
    value: &str,
) -> Result<(), String> {
    if document.is_none() {
        *document = Some(value.to_string());
    } else {
        question.push(value.to_string());
    }
    Ok(())
}

struct PlanRefusal {
    message: String,
    /// The profile cannot answer this shape; the general reader may.
    fallback: bool,
    /// The question names no entity; report `unknown` with a suggestion.
    unknown: bool,
}

impl PlanRefusal {
    fn refuse(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            fallback: false,
            unknown: false,
        }
    }

    fn fallback(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            fallback: true,
            unknown: false,
        }
    }

    fn unknown(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            fallback: false,
            unknown: true,
        }
    }
}

fn strip_in_book_cue(question: &str) -> String {
    let mut out = question.to_string();
    for cue in [
        "in this document",
        "in the document",
        "in this book",
        "in the book",
    ] {
        let lower = out.to_lowercase();
        if let Some(at) = lower.find(cue) {
            let before = out[..at].trim_end();
            let after = out[at + cue.len()..].trim_start();
            out = match (before.is_empty(), after.is_empty()) {
                (true, true) => String::new(),
                (true, false) => after.to_string(),
                (false, true) => before.to_string(),
                (false, false) => {
                    if after.starts_with(['?', '.', '!', ',', ';']) {
                        format!("{before}{after}")
                    } else {
                        format!("{before} {after}")
                    }
                }
            };
        }
    }
    out
}

fn q_tokens_early(question: &str) -> Vec<String> {
    tokens(question)
}

fn parse_plan(
    profile: &Profile,
    question: &str,
    aliases: &[(String, Vec<String>)],
    entities: &[Entity],
) -> Result<Vec<Query>, PlanRefusal> {
    let stripped = strip_in_book_cue(question);
    let question = stripped.as_str();
    let lower = question.to_lowercase();
    if ["this book", "this document", "the book", "the document"]
        .iter()
        .any(|phrase| {
            lower
                .match_indices(phrase)
                .any(|(at, _)| !lower[..at].ends_with("in "))
        })
        || lower
            .trim_end_matches(['?', '.', '!'])
            .trim_end()
            .ends_with(" this")
    {
        // The profile has no author relation; the general reader refuses too.
        return Err(PlanRefusal::fallback(
            "the question is about the document itself",
        ));
    }
    // The profile has no exact arithmetic or ranking shape; the general
    // reader does, and its count is over the same declared kinds.
    let numeric_or_ranking = q_tokens_early(question)
        .iter()
        .any(|token| matches!(token.as_str(), "most" | "least"))
        || ["divided by", "multiplied by", "times", "plus", "minus"]
            .iter()
            .any(|cue| lower.contains(cue));
    if numeric_or_ranking {
        return Err(PlanRefusal::fallback(
            "the profile has no arithmetic or ranking shape",
        ));
    }
    if let Some(name) = foreign_name(question, profile, aliases) {
        if let Some(suggestion) = transposed_entity(&name, entities) {
            return Err(PlanRefusal::unknown(format!(
                "no entity named `{name}` in this document; did you mean {suggestion}?"
            )));
        }
        return Err(PlanRefusal::refuse(format!(
            "`{name}` is not an entity in this document; one document per question (cross-document is not supported)"
        )));
    }
    if lower.starts_with("confirm that ") || lower.starts_with("is it true that ") {
        // The general reader has a slot-correct yes/no; let it answer.
        return Err(PlanRefusal::fallback(
            "cannot confirm a compound claim on the profile path",
        ));
    }
    let q_tokens = tokens(question);
    let passive = q_tokens.iter().any(|token| {
        matches!(
            token.as_str(),
            "was" | "were" | "is" | "are" | "been" | "being"
        )
    });
    if q_tokens.iter().any(|token| {
        matches!(
            token.as_str(),
            "not" | "never" | "no" | "without" | "cannot" | "none"
        ) || token.contains("n't")
    }) {
        return Err(PlanRefusal::refuse(
            "negation is not yet supported; I can answer the positive relation",
        ));
    }
    let mut queries = Vec::new();
    if profile
        .salience_phrases
        .iter()
        .any(|phrase| lower.contains(phrase))
    {
        queries.push(Query::Entities);
    }
    let entity_match = find_entity(&q_tokens, aliases);
    let by_position = q_tokens.iter().position(|token| token == "by");
    for relation in &profile.relations {
        let Some(cue_position) = find_cue(&q_tokens, &relation.cues) else {
            continue;
        };
        let primary = relation.roles[0].clone();
        let secondary = relation.roles.get(1).cloned();
        // An active subject before an agent cue cannot fill a patient-only
        // relation: `Paul killed` is not `Paul died`.
        if !passive
            && secondary.is_none()
            && q_tokens
                .get(cue_position)
                .is_some_and(|cue| relation.agent_cues.contains(cue))
            && entity_match
                .as_ref()
                .is_some_and(|(_, position)| *position < cue_position)
        {
            return Err(PlanRefusal::fallback(format!(
                "relation `{}` has no agent role; I can answer who was {}",
                relation.id, relation.label
            )));
        }
        let mut role = primary.clone();
        let mut filter = None;
        if let (Some(secondary), Some((entity, position))) = (&secondary, &entity_match) {
            if by_position.is_some_and(|by| by < *position) {
                filter = Some((secondary.clone(), entity.clone()));
            } else if *position > cue_position
                || by_position.is_some_and(|by| by > *position && by > cue_position)
            {
                role = secondary.clone();
                filter = Some((primary.clone(), entity.clone()));
            } else {
                // Subject before the verb: patient in a passive clause, agent
                // otherwise. `was Alia possessed` is not `Alia possessed`.
                let slot = if passive { &primary } else { secondary };
                filter = Some((slot.clone(), entity.clone()));
            }
        } else if let Some((entity, position)) = &entity_match
            && *position < cue_position
        {
            // The subject names the patient in a passive clause and the agent
            // in an active one. `was Alia possessed` is not `Alia possessed`.
            let slot = if passive {
                &primary
            } else {
                secondary.as_ref().unwrap_or(&primary)
            };
            filter = Some((slot.clone(), entity.clone()));
        } else if let Some((entity, position)) = &entity_match
            && secondary.is_none()
        {
            if *position > cue_position {
                return Err(PlanRefusal::fallback(format!(
                    "relation `{}` has no agent role; I can answer who was {}",
                    relation.id, relation.label
                )));
            }
            // The entity precedes the verb: it fills the relation's only role.
            filter = Some((primary.clone(), entity.clone()));
        }
        queries.push(Query::Relation(RelationQuery {
            relation: relation.id.clone(),
            role,
            filter,
        }));
    }
    if queries.is_empty() {
        // The profile cannot express this shape. The general reader may:
        // entity, definition, passages, and non-profile kinds are its own.
        return Err(PlanRefusal::fallback(format!(
            "profile `{}` has no shape for this question",
            profile.title
        )));
    }
    let roles: BTreeSet<&str> = queries
        .iter()
        .filter_map(|query| match query {
            Query::Relation(query) => Some(query.role.as_str()),
            Query::Entities => None,
        })
        .collect();
    if roles.len() > 1 {
        return Err(PlanRefusal::refuse(
            "combined questions must select the same role",
        ));
    }
    Ok(queries)
}

fn find_cue(words: &[String], cues: &BTreeSet<String>) -> Option<usize> {
    for index in 0..words.len() {
        for cue in cues {
            let cue_tokens = tokens(cue);
            if !cue_tokens.is_empty() && words[index..].starts_with(&cue_tokens) {
                return Some(index);
            }
        }
    }
    None
}

fn contains_cue(words: &[String], cues: &BTreeSet<String>) -> bool {
    find_cue(words, cues).is_some()
}

fn find_entity(tokens: &[String], aliases: &[(String, Vec<String>)]) -> Option<(String, usize)> {
    for index in 0..tokens.len() {
        for (id, alias) in aliases {
            if tokens[index..].starts_with(alias) {
                return Some((id.clone(), index));
            }
        }
    }
    None
}

fn load_profile(explicit: Option<&str>, title: &str) -> Result<Option<Profile>, String> {
    if let Some(dir) = explicit {
        return load_profile_dir(Path::new(dir)).map(Some);
    }
    let root = crate::workspace_root().join("corpora/profiles");
    let entries = fs::read_dir(&root).map_err(|error| format!("{}: {error}", root.display()))?;
    let mut matches = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        if !entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir()
        {
            continue;
        }
        let dir = entry.path();
        if !dir.join("profile.tsv").is_file() {
            continue;
        }
        let profile = load_profile_dir(&dir)?;
        if title.contains(&profile.match_text) {
            matches.push(profile);
        }
    }
    match matches.len() {
        0 => Ok(None),
        1 => Ok(Some(matches.remove(0))),
        _ => Err("multiple profiles matched; pass `--profile <dir>`".to_string()),
    }
}

fn load_profile_dir(dir: &Path) -> Result<Profile, String> {
    let path = dir.join("profile.tsv");
    let input =
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut title = None;
    let mut match_text = None;
    let mut entities = None;
    let mut events = None;
    let mut roles = None;
    let mut cue_lexicon = None;
    let mut scopes = None;
    let mut narrative = None;
    let mut salience = "mentions".to_string();
    let mut limit = DEFAULT_LIMIT;
    let mut entity_label = "entities".to_string();
    let mut intersection_label = "in both".to_string();
    let mut salience_phrases = Vec::new();
    let mut negation_cues = BTreeSet::new();
    let mut reported_cues = BTreeSet::new();
    let mut modal_cues = BTreeSet::new();
    let mut pronouns = BTreeSet::new();
    let mut clause_markers = BTreeSet::new();
    let mut passive_cues = BTreeSet::new();
    let mut future_cues = BTreeSet::new();
    let mut conditional_cues = BTreeSet::new();
    let mut relations = Vec::new();
    let mut relation_cues = BTreeMap::<String, String>::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        let line_no = index + 1;
        match fields.first().copied() {
            Some("title") if fields.len() == 2 => title = Some(fields[1].to_string()),
            Some("match") if fields.len() == 2 => match_text = Some(fields[1].to_lowercase()),
            Some("entities") if fields.len() == 2 => entities = Some(resolve_path(dir, fields[1])),
            Some("events") if fields.len() == 2 => events = Some(resolve_path(dir, fields[1])),
            Some("roles") if fields.len() == 2 => roles = Some(resolve_path(dir, fields[1])),
            Some("cue_lexicon") if fields.len() == 2 => {
                cue_lexicon = Some(resolve_path(dir, fields[1]));
            }
            Some("scopes") if fields.len() == 2 => scopes = Some(resolve_path(dir, fields[1])),
            Some("narrative") if fields.len() == 2 => {
                narrative = Some(resolve_path(dir, fields[1]));
            }
            Some("salience") if fields.len() == 2 => salience = fields[1].to_string(),
            Some("limit") if fields.len() == 2 => {
                limit = fields[1]
                    .parse()
                    .map_err(|_| format!("{}:{line_no}: invalid limit", path.display()))?;
                if limit == 0 {
                    return Err(format!(
                        "{}:{line_no}: limit must be positive",
                        path.display()
                    ));
                }
            }
            Some("entity_label") if fields.len() == 2 => entity_label = fields[1].to_string(),
            Some("intersection_label") if fields.len() == 2 => {
                intersection_label = fields[1].to_string();
            }
            Some("entity_query") if fields.len() == 2 => {
                salience_phrases = fields[1]
                    .split('|')
                    .map(|phrase| phrase.trim().to_lowercase())
                    .filter(|phrase| !phrase.is_empty())
                    .collect();
            }
            Some("negation") if fields.len() == 2 => {
                negation_cues = support_cues(fields[1]);
            }
            Some("reported") if fields.len() == 2 => {
                reported_cues = support_cues(fields[1]);
            }
            Some("modal") if fields.len() == 2 => {
                modal_cues = support_cues(fields[1]);
            }
            Some("pronoun") if fields.len() == 2 => {
                pronouns = support_cues(fields[1]);
            }
            Some("clause") if fields.len() == 2 => {
                clause_markers = support_cues(fields[1]);
            }
            Some("passive") if fields.len() == 2 => {
                passive_cues = support_cues(fields[1]);
            }
            Some("future") if fields.len() == 2 => {
                future_cues = support_cues(fields[1]);
            }
            Some("conditional") if fields.len() == 2 => {
                conditional_cues = support_cues(fields[1]);
            }
            Some(key)
                if (key == "relation" || key == "state")
                    && (fields.len() == 5 || fields.len() == 6) =>
            {
                let state = key == "state";
                let id = fields[1].trim();
                let label = fields[2].trim();
                let roles = fields[4]
                    .split('|')
                    .map(|role| role.trim().to_string())
                    .filter(|role| !role.is_empty())
                    .collect::<Vec<_>>();
                let cues = fields[3]
                    .split('|')
                    .map(|cue| cue.trim().to_lowercase())
                    .filter(|cue| !cue.is_empty())
                    .collect::<BTreeSet<_>>();
                if id.is_empty() || label.is_empty() || cues.is_empty() || roles.is_empty() {
                    return Err(format!("{}:{line_no}: invalid relation", path.display()));
                }
                if relations
                    .iter()
                    .any(|relation: &Relation| relation.id == id)
                {
                    return Err(format!(
                        "{}:{line_no}: duplicate relation `{id}`",
                        path.display()
                    ));
                }
                for cue in &cues {
                    if let Some(other) = relation_cues.insert(cue.clone(), id.to_string()) {
                        return Err(format!(
                            "{}:{line_no}: cue `{cue}` is shared with relation `{other}`",
                            path.display()
                        ));
                    }
                }
                let agent_cues = match fields.get(5) {
                    None => BTreeSet::new(),
                    Some(field) => {
                        let Some(list) = field.trim().strip_prefix("agent=") else {
                            return Err(format!(
                                "{}:{line_no}: relation field must be `agent=<cues>`",
                                path.display()
                            ));
                        };
                        list.split('|')
                            .map(|cue| cue.trim().to_lowercase())
                            .filter(|cue| !cue.is_empty())
                            .collect()
                    }
                };
                relations.push(Relation {
                    id: id.to_string(),
                    label: label.to_string(),
                    cues,
                    roles,
                    state,
                    agent_cues,
                });
            }
            Some(key) => {
                return Err(format!(
                    "{}:{line_no}: unknown or malformed profile key `{key}`",
                    path.display()
                ));
            }
            None => {}
        }
    }
    let title = title.unwrap_or_else(|| {
        dir.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("profile")
            .to_string()
    });
    let match_text = match_text.ok_or_else(|| format!("{}: missing `match`", path.display()))?;
    let entities = entities.ok_or_else(|| format!("{}: missing `entities`", path.display()))?;
    if salience != "mentions" {
        return Err(format!(
            "{}: unsupported salience `{salience}`; expected mentions",
            path.display()
        ));
    }
    if !relations.is_empty() {
        if events.is_none() {
            return Err(format!("{}: relations require `events`", path.display()));
        }
        if roles.is_none() {
            return Err(format!("{}: relations require `roles`", path.display()));
        }
    }
    if let Some(cue_lexicon) = &cue_lexicon {
        let input = fs::read_to_string(cue_lexicon)
            .map_err(|error| format!("{}: {error}", cue_lexicon.display()))?;
        for (index, raw) in input.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 2 || fields.len() > 3 {
                return Err(format!(
                    "{}:{}: expected relation, cue, optional source",
                    cue_lexicon.display(),
                    index + 1
                ));
            }
            let relation_id = fields[0].trim();
            let cue = fields[1].trim().to_lowercase();
            if relation_id.is_empty() || cue.is_empty() {
                return Err(format!(
                    "{}:{}: empty relation or cue",
                    cue_lexicon.display(),
                    index + 1
                ));
            }
            let Some(relation) = relations
                .iter_mut()
                .find(|relation| relation.id == relation_id)
            else {
                return Err(format!(
                    "{}:{}: unknown relation `{relation_id}`",
                    cue_lexicon.display(),
                    index + 1
                ));
            };
            if let Some(other) = relation_cues.get(&cue)
                && other != relation_id
            {
                return Err(format!(
                    "{}:{}: cue `{cue}` is shared with relation `{other}`",
                    cue_lexicon.display(),
                    index + 1
                ));
            }
            relation_cues.insert(cue.clone(), relation_id.to_string());
            relation.cues.insert(cue);
        }
    }
    Ok(Profile {
        dir: dir.to_path_buf(),
        title,
        match_text,
        entities,
        events,
        roles,
        cue_lexicon,
        scopes,
        narrative,
        salience,
        limit,
        entity_label,
        intersection_label,
        salience_phrases,
        negation_cues,
        reported_cues,
        modal_cues,
        pronouns,
        clause_markers,
        passive_cues,
        future_cues,
        conditional_cues,
        relations,
    })
}

fn support_cues(field: &str) -> BTreeSet<String> {
    field
        .split('|')
        .map(|cue| cue.trim().to_lowercase())
        .filter(|cue| !cue.is_empty())
        .collect()
}

fn resolve_path(dir: &Path, value: &str) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        dir.join(path)
    }
}

/// A scope or comparison cue in the question means the discovery path, even
/// when a profile matched. The authoritative parse stays in `rheo-read`; this
/// only decides which path owns the question.
/// `what does it say about X` is a mention query; the profile path has no such
/// shape, so it goes to discovery.
fn asks_about(question: &str) -> bool {
    let lower = question.to_lowercase();
    ["what does it say about ", "what about ", "tell me about "]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
        || lower.contains(" say about ")
}

fn asks_how_to(question: &str) -> bool {
    let lower = question.trim_start().to_lowercase();
    [
        "how do i ",
        "how can i ",
        "how should i ",
        "how could i ",
        "how would i ",
        "how do we ",
        "how can we ",
        "how do you ",
        "how can you ",
        "how to ",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

/// Detect explicit user intent asking for a suggestion (`suggest ...`,
/// `can you suggest ...`, `what do you suggest?`), returning the cleaned
/// inner question (or `""` for general S1 book suggestions).
fn strip_suggest_intent(question: &str) -> Option<String> {
    let trimmed = question.trim();
    let lower = trimmed.to_ascii_lowercase();
    for general in [
        "what do you suggest",
        "what would you suggest",
        "what could i ask",
        "what can i ask",
        "what else can i ask",
        "suggest questions",
        "suggest some questions",
        "suggest a question",
    ] {
        if lower.starts_with(general) {
            return Some(String::new());
        }
    }
    for prefix in [
        "can you suggest ",
        "could you suggest ",
        "would you suggest ",
        "please suggest ",
        "suggest ",
        "what if i want to ",
        "what if i need to ",
    ] {
        if lower.starts_with(prefix) {
            let rest = trimmed[prefix.len()..].trim();
            let rest_low = rest.to_ascii_lowercase();
            for bridge in ["a way to ", "how to "] {
                if rest_low.starts_with(bridge) {
                    return Some(format!("how to {}", rest[bridge.len()..].trim()));
                }
            }
            if prefix.starts_with("what if i ") {
                return Some(format!("how to {rest}"));
            }
            return Some(rest.to_string());
        }
    }
    for prefix in ["how might i ", "how might we ", "how might you "] {
        if lower.starts_with(prefix) {
            return Some(format!("how to {}", trimmed[prefix.len()..].trim()));
        }
    }
    if lower.starts_with("could it ") {
        return Some(trimmed["could it ".len()..].trim().to_string());
    }
    None
}

/// True when the prompt has more than one sentence boundary. The discovery
/// reader answers the last interrogative; the profile plan reads one question.
fn has_multiple_sentences(question: &str) -> bool {
    let mut count = 0;
    for (index, ch) in question.char_indices() {
        if !matches!(ch, '.' | '?' | '!') {
            continue;
        }
        let end = index + ch.len_utf8();
        if question[end..]
            .chars()
            .next()
            .is_none_or(char::is_whitespace)
        {
            count += 1;
            if count > 1 {
                return true;
            }
        }
    }
    false
}

/// `on page 185`, `pages 180-185`, `page 180 to 185`. An interval; a single
/// page is a one-page interval.
fn page_cue(question: &str, last_page: usize) -> Option<(usize, usize)> {
    let words = tokens(question);
    for (index, word) in words.iter().enumerate() {
        if word != "page" && word != "pages" {
            continue;
        }
        let relation = index.checked_sub(1).map(|before| words[before].as_str());
        let next = words.get(index + 1)?;
        if let Some((left, right)) = next.split_once('-')
            && let (Ok(left), Ok(right)) = (left.parse::<usize>(), right.parse::<usize>())
        {
            return Some((left.min(right), left.max(right)));
        }
        let first = next.parse::<usize>().ok()?;
        let join = words.get(index + 2).map(String::as_str);
        let second = words
            .get(index + 3)
            .and_then(|word| word.parse::<usize>().ok())
            .or_else(|| join.and_then(|word| word.parse::<usize>().ok()));
        match relation {
            Some("before") => return Some((1, first.saturating_sub(1).max(1))),
            Some("after") => return Some(((first + 1).min(last_page), last_page)),
            Some("between" | "from") => {
                if let Some(second) = second {
                    return Some((first.min(second), first.max(second)));
                }
            }
            _ => {}
        }
        if let Some(second) = second {
            return Some((first.min(second), first.max(second)));
        }
        return Some((first, first));
    }
    None
}

fn asks_scoped(question: &str) -> bool {
    let lower = question.to_lowercase();
    let cue = ["chapter ", "section ", "part "]
        .iter()
        .any(|cue| lower.contains(cue));
    let comparison = [
        " remain",
        " same",
        " differ",
        " change",
        " changed",
        " still",
        " consistent",
        " match",
    ]
    .iter()
    .any(|word| lower.contains(word));
    cue || comparison
}

fn discovery_args(options: &Options) -> Vec<String> {
    let question = options
        .query_atom
        .as_deref()
        .unwrap_or_else(|| options.question());
    let mut args = vec![
        "--discover".to_string(),
        options.document.clone(),
        question.to_string(),
    ];
    if let Some(dir) = &options.cache_dir {
        args.push("--cache-dir".to_string());
        args.push(dir.clone());
    }
    if options.json {
        args.push("--json".to_string());
    }
    if options.explain {
        args.push("--explain".to_string());
    }
    if options.why {
        args.push("--why".to_string());
    }
    if let Some(chapter) = options.chapter {
        args.push("--chapter".to_string());
        args.push(chapter.to_string());
    }
    if let Some(section) = &options.section {
        args.push("--section".to_string());
        args.push(section.clone());
    }
    if let Some(pages) = &options.pages {
        args.push("--pages".to_string());
        args.push(pages.clone());
    }
    if let Some(what_if) = &options.what_if {
        args.push("--what-if".to_string());
        args.push(what_if.clone());
    }
    if let Some(cert) = &options.cert {
        args.push("--cert".to_string());
        args.push(cert.clone());
    }
    if let Some(retract) = &options.retract {
        args.push("--retract".to_string());
        args.push(retract.clone());
    }
    if let Some(test) = &options.test {
        args.push("--test".to_string());
        args.push(test.clone());
    }
    if let Some(cert) = &options.answer_cert {
        args.push("--answer-cert".to_string());
        args.push(cert.clone());
    }
    if let Some(query_atom) = &options.query_atom {
        args.push("--query-atom".to_string());
        args.push(query_atom.clone());
    }
    if options.any {
        args.push("--any".to_string());
    }
    if options.all {
        args.push("--all".to_string());
    }
    if let Some(roster) = &options.roster {
        args.push("--roster".to_string());
        args.push(roster.clone());
    }
    if let Some(states) = &options.states {
        args.push("--states".to_string());
        args.push(states.clone());
    }
    if options.suggest {
        args.push("--suggest".to_string());
        if let Some(limit) = options.limit {
            args.push("--limit".to_string());
            args.push(limit.to_string());
        }
    }
    args
}

/// Flags that consume the next argument. Without this, a flag's value is
/// mistaken for the document or the question (`--overview --cache-dir X`).
const VALUE_FLAGS: &[&str] = &[
    "--cache",
    "--cache-dir",
    "--what-if",
    "--wordnet",
    "--verbnet",
    "--roster",
    "--states",
    "--lexicon",
    "--chapter",
    "--section",
    "--pages",
    "--limit",
    "--top",
    "--through-page",
    "--through-scope",
    "--as-of",
    "--profile",
    "--against",
    "--cert",
    "--retract",
    "--query-atom",
];

fn split_discover(args: &[String]) -> (Vec<String>, Vec<String>) {
    let mut positionals = Vec::new();
    let mut rest = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--discover" {
            index += 1;
            continue;
        }
        if arg.starts_with('-') {
            rest.push(arg.clone());
            if VALUE_FLAGS.contains(&arg.as_str())
                && let Some(value) = args.get(index + 1)
            {
                rest.push(value.clone());
                index += 2;
                continue;
            }
            index += 1;
            continue;
        }
        positionals.push(arg.clone());
        index += 1;
    }
    (positionals, rest)
}

fn print_soft_answer(question: &str, fact: &rheo_host::soft::SoftAssertion, json: bool) {
    if json {
        println!(
            "{}",
            Json::object(vec![
                ("question", Json::string(question)),
                ("status", Json::string("answer")),
                ("reason", Json::Null),
                ("tier", Json::string("user_asserted")),
                ("soft_fact", Json::string(&fact.sentence)),
                ("rows", Json::Array(Vec::new())),
            ])
            .render()
        );
    } else {
        println!("answer: yes — user asserted (soft fact: {})", fact.sentence);
    }
}

fn autocorrect_questions(options: &mut Options) {
    if options.questions.is_empty() || !Path::new(&options.document).is_file() {
        return;
    }
    let Ok(text) = load_document(
        &options.document,
        options.cache_dir.as_deref(),
        options.refresh,
    ) else {
        return;
    };
    let pages = parse_pages(&text);
    let mut vocabulary = BTreeSet::new();
    for page in &pages {
        for token in tokens(&page.text) {
            if token.chars().count() >= 3 && token.chars().all(char::is_alphabetic) {
                vocabulary.insert(token);
            }
        }
    }
    if vocabulary.is_empty() {
        return;
    }
    for question in &mut options.questions {
        let (corrected, corrections) = autocorrect(question, &vocabulary);
        if !corrections.is_empty() {
            for (from, to) in corrections {
                eprintln!("autocorrect: `{from}` -> `{to}`");
            }
            *question = corrected;
        }
    }
}

fn autocorrect(question: &str, vocabulary: &BTreeSet<String>) -> (String, Vec<(String, String)>) {
    let mut out = String::with_capacity(question.len());
    let mut corrections = Vec::new();
    let chars: Vec<(usize, char)> = question.char_indices().collect();
    let mut index = 0usize;
    // The first word is the command or imperative (`describe`, `compact`,
    // `explain`). Correcting it turns a request into a third-person statement;
    // a typo there is better left for the user to see than silently rewritten.
    let mut first_word = true;
    while index < chars.len() {
        let (start, ch) = chars[index];
        if !ch.is_alphabetic() {
            out.push(ch);
            index += 1;
            continue;
        }
        let mut end = index;
        while end + 1 < chars.len() && chars[end + 1].1.is_alphabetic() {
            end += 1;
        }
        let stop = chars[end].0 + chars[end].1.len_utf8();
        let word = &question[start..stop];
        let lower = word.to_lowercase();
        let length = lower.chars().count();
        if !first_word
            && *word == lower
            && length >= 5
            && !rheo_simplify::is_protected_intent_word(&lower)
            && !vocabulary.contains(&lower)
            && let Some(replacement) = closest(&lower, vocabulary)
        {
            out.push_str(&replacement);
            corrections.push((lower.clone(), replacement));
        } else {
            out.push_str(word);
        }
        first_word = false;
        index = end + 1;
    }
    (out, corrections)
}

fn closest(word: &str, vocabulary: &BTreeSet<String>) -> Option<String> {
    let mut found = None;
    let first = word.chars().next()?;
    for candidate in vocabulary {
        if !candidate.starts_with(first)
            || candidate.chars().count().abs_diff(word.chars().count()) > 1
        {
            continue;
        }
        if !one_edit(word, candidate) {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(candidate.clone());
    }
    found
}

fn one_edit(left: &str, right: &str) -> bool {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();
    if left == right || left.len().abs_diff(right.len()) > 1 {
        return false;
    }
    let (short, long) = if left.len() <= right.len() {
        (&left, &right)
    } else {
        (&right, &left)
    };
    let mut i = 0usize;
    let mut j = 0usize;
    let mut edits = 0usize;
    while i < short.len() && j < long.len() {
        if short[i] == long[j] {
            i += 1;
            j += 1;
            continue;
        }
        edits += 1;
        if edits > 1 {
            return false;
        }
        if short.len() == long.len() {
            i += 1;
            j += 1;
        } else {
            j += 1;
        }
    }
    edits + (long.len() - j) <= 1
}

fn ask_discover(args: &[String]) -> Result<u8, String> {
    let test_at = args.iter().position(|arg| arg == "--test");
    if let Some(at) = test_at {
        let spec = args.get(at + 1).map(String::as_str).unwrap_or_default();
        if spec != "support" {
            return Err(format!(
                "`--test {spec}` applies to profile-ledger answers; discovery supports `--test support` with --json"
            ));
        }
    }
    let cert_at = args.iter().position(|arg| arg == "--answer-cert");
    let answer_cert = cert_at.map(|at| args.get(at + 1).cloned().unwrap_or_default());
    let filtered;
    let args = if test_at.is_some() || cert_at.is_some() {
        filtered = args
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                Some(*index) != test_at
                    && Some(*index) != test_at.map(|at| at + 1)
                    && Some(*index) != cert_at
                    && Some(*index) != cert_at.map(|at| at + 1)
            })
            .map(|(_, arg)| arg.clone())
            .collect::<Vec<_>>();
        filtered.as_slice()
    } else {
        args
    };
    let support_test = test_at.is_some();
    let overview = args.iter().any(|arg| arg == "--overview");
    let suggest = args.iter().any(|arg| arg == "--suggest");
    let (positionals, mut rest) = split_discover(args);
    if (support_test || answer_cert.is_some()) && !rest.iter().any(|arg| arg == "--json") {
        rest.push("--json".to_string());
        eprintln!("note: discovery certificate/support gate forces JSON");
    }
    let cache = rest_cache(args);
    let (document, question) = if positionals.is_empty() && suggest && crate::library::has_books() {
        (
            crate::library::resolve_for_question("", 5, cache.as_deref())?,
            None,
        )
    } else {
        let wanted = if overview || suggest { 1 } else { 2 };
        if positionals.len() < wanted {
            return Err("`--discover` expects <document> \"<question>\"".to_string());
        }
        (
            positionals[0].clone(),
            positionals
                .get(1)
                .filter(|q| !q.trim().is_empty())
                .map(|q| strip_document_title(q, &positionals[0])),
        )
    };
    // `ask` calls it `--cache-dir`; `rheo-read` calls it `--cache`.
    for arg in &mut rest {
        if arg == "--cache-dir" {
            *arg = "--cache".to_string();
        }
    }
    let reader = reader_binary().ok_or_else(|| {
        "cannot find `rheo-read`; set RHEO_READ_BIN or build the workspace".to_string()
    })?;
    // `rheo-read` reads text. Extract a PDF through the same cache `ask` uses.
    let document = if document.to_lowercase().ends_with(".pdf") {
        let text = load_document(&document, cache.as_deref(), false)?;
        discovery_text(&text, cache.as_deref())?
    } else {
        document
    };
    // The daily path carries no lexicon flags: resolve them here.
    if !rest.iter().any(|arg| arg == "--wordnet") {
        match find_lexicons() {
            Some((wordnet, verbnet)) => {
                rest.push("--wordnet".to_string());
                rest.push(wordnet.display().to_string());
                if let Some(verbnet) = verbnet {
                    rest.push("--verbnet".to_string());
                    rest.push(verbnet.display().to_string());
                }
            }
            None => {
                eprintln!("note: no WordNet found; set RHEO_LEXICONS to the lexicons directory")
            }
        }
    }
    let registry = crate::plugin_host::CliRegistry::load();
    let question = question.map(|q| registry.normalize(&q));
    let branch_mode = rest
        .iter()
        .any(|arg| arg == "--retract" || arg == "--query-atom");
    let scope_mode = rest.iter().any(|arg| arg == "--any" || arg == "--all");
    let mut command = Command::new(reader);
    command.arg(if branch_mode { "--branch" } else { "--ask" });
    if scope_mode {
        command.arg("--scope").arg(&document);
    } else {
        command.arg("--text").arg(&document);
    }
    if let Some(question) = &question {
        command.arg("--question").arg(question);
    }
    command.args(&rest);
    let json = rest.iter().any(|arg| arg == "--json");
    if support_test || answer_cert.is_some() {
        let output = command
            .output()
            .map_err(|error| format!("rheo-read: {error}"))?;
        let code = output.status.code().unwrap_or(3);
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let value: serde_json::Value = match serde_json::from_str(&stdout) {
            Ok(value) => value,
            Err(error) => return Err(format!("discovery JSON: {error}")),
        };
        if let Some(path) = answer_cert {
            write_discovery_cert(&value, &document, Path::new(&path))?;
        }
        if support_test {
            match support_gate_json(&stdout) {
                Ok((checked, provenance)) => {
                    std::io::stdout()
                        .write_all(&output.stdout)
                        .map_err(|error| format!("stdout: {error}"))?;
                    std::io::stderr()
                        .write_all(&output.stderr)
                        .map_err(|error| format!("stderr: {error}"))?;
                    if provenance == 0 {
                        eprintln!("support: ok ({checked} rows)");
                    } else {
                        eprintln!("support: ok ({checked} rows; {provenance} provenance-only)");
                    }
                    return Ok(code as u8);
                }
                Err(error) => {
                    std::io::stdout()
                        .write_all(&output.stdout)
                        .map_err(|error| format!("stdout: {error}"))?;
                    std::io::stderr()
                        .write_all(&output.stderr)
                        .map_err(|error| format!("stderr: {error}"))?;
                    eprintln!("support: failed: {error}");
                    return Ok(1);
                }
            }
        }
        std::io::stdout()
            .write_all(&output.stdout)
            .map_err(|error| format!("stdout: {error}"))?;
        std::io::stderr()
            .write_all(&output.stderr)
            .map_err(|error| format!("stderr: {error}"))?;
        return Ok(code as u8);
    }
    if let Some(q) = &question
        && (asks_how_to(q) || suggest)
        && registry.has_fallback()
    {
        let output = command
            .output()
            .map_err(|error| format!("rheo-read: {error}"))?;
        let code = output.status.code().unwrap_or(3);
        if code != 1 {
            std::io::stdout()
                .write_all(&output.stdout)
                .map_err(|e| format!("stdout: {e}"))?;
            std::io::stderr()
                .write_all(&output.stderr)
                .map_err(|e| format!("stderr: {e}"))?;
            return Ok(code as u8);
        }
        if let Some(found) = registry.resolve_fallback(&crate::plugin_host::FallbackContext {
            question: q,
            document: None,
            suggest,
        }) {
            if json {
                let suggestions: Vec<Json> = found
                    .lines
                    .iter()
                    .map(|(cmd_line, quote)| {
                        Json::object(vec![
                            ("kind", Json::string("template")),
                            ("text", Json::string(cmd_line)),
                            (
                                "reason",
                                Json::string(format!("attested in `{}`", found.source)),
                            ),
                            ("suggested_not_observed", Json::bool(true)),
                            (
                                "basis",
                                Json::array(vec![Json::object(vec![
                                    ("source", Json::string(&found.source)),
                                    ("quote", Json::string(quote)),
                                ])]),
                            ),
                        ])
                    })
                    .collect();
                println!(
                    "{}",
                    Json::object(vec![
                        ("question", Json::string(q)),
                        ("status", Json::string("answer")),
                        ("source", Json::string(&found.source)),
                        ("suggestions", Json::array(suggestions)),
                    ])
                    .render()
                );
            } else {
                println!("question: {q}");
                println!("source: {}", found.source);
                for (cmd_line, quote) in &found.lines {
                    println!("  - {cmd_line} — \"{quote}\"");
                }
                println!("note: from `{}`, not observed in document", found.source);
                if suggest && let Some((cmd_line, quote)) = found.lines.first() {
                    println!("suggestions (suggested, not observed):");
                    println!("  - [template] {cmd_line}");
                    println!("    reason: attested in `{}`", found.source);
                    println!("    basis: {} — \"{quote}\"", found.source);
                }
            }
            return Ok(0);
        }
        std::io::stdout()
            .write_all(&output.stdout)
            .map_err(|e| format!("stdout: {e}"))?;
        std::io::stderr()
            .write_all(&output.stderr)
            .map_err(|e| format!("stderr: {e}"))?;
        return Ok(code as u8);
    }
    let status = command
        .status()
        .map_err(|error| format!("rheo-read: {error}"))?;
    Ok(status.code().unwrap_or(3) as u8)
}

fn support_gate_json(stdout: &str) -> Result<(usize, usize), String> {
    let value: serde_json::Value =
        serde_json::from_str(stdout).map_err(|error| format!("discovery JSON: {error}"))?;
    let mut checked = 0usize;
    let mut provenance = 0usize;
    for key in ["rows", "witnesses"] {
        if let Some(rows) = value.get(key).and_then(|rows| rows.as_array()) {
            for row in rows {
                check_support_row(row, &mut checked, &mut provenance)?;
            }
        }
    }
    for key in ["before", "after"] {
        if let Some(rows) = value
            .get(key)
            .and_then(|answer| answer.get("rows"))
            .and_then(|rows| rows.as_array())
        {
            for row in rows {
                check_support_row(row, &mut checked, &mut provenance)?;
            }
        }
    }
    Ok((checked, provenance))
}

fn check_support_row(
    row: &serde_json::Value,
    checked: &mut usize,
    provenance: &mut usize,
) -> Result<(), String> {
    let status = row
        .get("support")
        .and_then(|support| support.get("status"))
        .and_then(|status| status.as_str())
        .ok_or_else(|| "row has no support status".to_string())?;
    *checked += 1;
    match status {
        "supported" => Ok(()),
        "provenance" => {
            *provenance += 1;
            Ok(())
        }
        "unknown" | "unsupported" => {
            let detail = row
                .get("support")
                .and_then(|support| support.get("detail"))
                .and_then(|detail| detail.as_str())
                .unwrap_or("no detail");
            let page = row.get("page").and_then(|page| page.as_u64()).unwrap_or(0);
            Err(format!("p{page}: {status}: {detail}"))
        }
        other => Err(format!("unknown support status `{other}`")),
    }
}

/// `RHEO_LEXICONS`, the working directory, or the checkout above the binary.
fn find_lexicons() -> Option<(std::path::PathBuf, Option<std::path::PathBuf>)> {
    let mut starts: Vec<std::path::PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("RHEO_LEXICONS") {
        starts.push(std::path::PathBuf::from(dir));
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    if let Some(exe) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
    {
        starts.push(exe);
    }
    for start in starts {
        let mut current = Some(start.as_path());
        while let Some(dir) = current {
            let roots = [dir.to_path_buf(), dir.join("training/lexicons")];
            if let Some(root) = roots
                .into_iter()
                .find(|root| root.join("wordnet-3.1/dict").is_dir())
            {
                let wordnet = root.join("wordnet-3.1/dict");
                let verbnet = root.join("verbnet-3.3");
                return Some((wordnet, verbnet.is_dir().then_some(verbnet)));
            }
            current = dir.parent();
        }
    }
    None
}

fn rest_cache(args: &[String]) -> Option<String> {
    args.windows(2)
        .find(|pair| pair[0] == "--cache-dir" || pair[0] == "--cache")
        .map(|pair| pair[1].clone())
}

/// The extracted text of a PDF, written where discovery can read it.
fn discovery_text(text: &str, cache: Option<&str>) -> Result<String, String> {
    let dir = cache
        .map(PathBuf::from)
        .unwrap_or_else(rheo_host::default_cache_dir);
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    let path = dir.join(format!("discover-{:016x}.txt", hasher.finish()));
    fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(path.display().to_string())
}

fn reader_binary() -> Option<std::path::PathBuf> {
    if let Ok(path) = std::env::var("RHEO_READ_BIN") {
        let path = std::path::PathBuf::from(path);
        return path.is_file().then_some(path);
    }
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent();
    while let Some(parent) = dir {
        let candidate = parent.join("rheo-read");
        if candidate.is_file() {
            return Some(candidate);
        }
        dir = parent.parent();
    }
    None
}

/// `branch-report <document> --retract <atom> --query-atom <atom> [--out <file>]`:
/// project a branch result as a constructed Markdown report. The report names the
/// assumption; a write needs `--yes`.
pub(crate) fn branch_report_command(args: &[String]) -> Result<ExitCode, String> {
    let mut document: Option<String> = None;
    let mut retract: Option<String> = None;
    let mut query_atom: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    let mut yes = false;
    let mut json = false;
    let mut roster: Option<String> = None;
    let mut cache: Option<String> = None;
    let mut wordnet: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--retract" => {
                retract = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--retract` requires a ground atom".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--query-atom" => {
                query_atom = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--query-atom` requires a ground atom".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(
                    args.get(index + 1)
                        .ok_or_else(|| "`--out` requires a path".to_string())?,
                ));
                index += 2;
            }
            "--roster" => {
                roster = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--roster` requires a TSV".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--cache" | "--cache-dir" => {
                cache = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--cache` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--wordnet" => {
                wordnet = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--wordnet` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--yes" | "-y" => {
                yes = true;
                index += 1;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if document.is_some() {
                    return Err(format!("unexpected argument `{value}`"));
                }
                document = Some(value.to_string());
                index += 1;
            }
        }
    }
    let document = document.ok_or_else(|| "`branch-report` needs a document".to_string())?;
    let retract = retract.ok_or_else(|| "`branch-report` needs `--retract`".to_string())?;
    let query_atom =
        query_atom.ok_or_else(|| "`branch-report` needs `--query-atom`".to_string())?;

    let reader = reader_binary().ok_or_else(|| {
        "cannot find `rheo-read`; set RHEO_READ_BIN or build the workspace".to_string()
    })?;
    let mut command = Command::new(reader);
    command
        .arg("--branch")
        .arg("--json")
        .arg("--text")
        .arg(&document)
        .arg("--retract")
        .arg(&retract)
        .arg("--query-atom")
        .arg(&query_atom);
    if let Some(roster) = &roster {
        command.arg("--roster").arg(roster);
    }
    if let Some(cache) = &cache {
        command.arg("--cache").arg(cache);
    }
    match wordnet.or_else(|| find_lexicons().map(|(wordnet, _)| wordnet.display().to_string())) {
        Some(wordnet) => {
            command.arg("--wordnet").arg(wordnet);
        }
        None => return Err("no WordNet found; set RHEO_LEXICONS or pass --wordnet".to_string()),
    }
    let output = command
        .output()
        .map_err(|error| format!("rheo-read: {error}"))?;
    if !output.status.success() {
        std::io::stderr()
            .write_all(&output.stderr)
            .map_err(|error| format!("stderr: {error}"))?;
        return Ok(ExitCode::from(output.status.code().unwrap_or(3) as u8));
    }
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|error| format!("rheo-read: {error}"))?;
    let assumption = value
        .get("assumption")
        .and_then(|value| value.as_str())
        .unwrap_or(&retract)
        .to_string();
    let query = value
        .get("query")
        .and_then(|value| value.as_str())
        .unwrap_or(&query_atom)
        .to_string();
    let before = value
        .get("before")
        .and_then(|value| value.as_str())
        .unwrap_or("unknown")
        .to_string();
    let after = value
        .get("after")
        .and_then(|value| value.as_str())
        .unwrap_or("unknown")
        .to_string();
    let changed = value
        .get("changed")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    let witnesses = value
        .get("witnesses")
        .and_then(|value| value.as_array())
        .map(|rows| {
            rows.iter()
                .map(|row| rheo_build::BranchWitness {
                    document: row
                        .get("document")
                        .and_then(|value| value.as_str())
                        .unwrap_or("")
                        .to_string(),
                    page: row
                        .get("page")
                        .and_then(|value| value.as_u64())
                        .unwrap_or(1) as usize,
                    range_end: row
                        .get("range_end")
                        .and_then(|value| value.as_u64())
                        .unwrap_or_else(|| {
                            row.get("page")
                                .and_then(|value| value.as_u64())
                                .unwrap_or(1)
                        }) as usize,
                    sentence: row
                        .get("sentence")
                        .and_then(|value| value.as_str())
                        .unwrap_or("")
                        .to_string(),
                    tier: row
                        .get("tier")
                        .and_then(|value| value.as_str())
                        .unwrap_or("Hypothetical")
                        .to_string(),
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let build = rheo_build::project_branch(rheo_build::BranchProjection {
        query,
        assumption: assumption.clone(),
        before,
        after,
        changed,
        witnesses,
        destination: out.clone(),
    })?;
    let rendered = rheo_build::render(&build.artifact)?;
    if json {
        println!(
            "{}",
            serde_json::json!({
                "artifact": rendered,
                "assumption": assumption,
                "destination": out.as_ref().map(|path| path.display().to_string()),
            })
        );
    } else {
        println!("{rendered}");
    }
    if let Some(path) = &out {
        if path.is_absolute()
            || path
                .components()
                .any(|component| !matches!(component, Component::Normal(_) | Component::CurDir))
        {
            return Err("the report path must stay inside the current directory".to_string());
        }
        if yes {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("{}: {error}", parent.display()))?;
            }
            fs::write(path, &rendered).map_err(|error| format!("{}: {error}", path.display()))?;
            if !json {
                println!("wrote {} (constructed, not observed)", path.display());
            }
        } else if !json {
            println!("add --yes to write this report");
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// `check-scope <cert> [--scope <dir>]`: verify a multi-document certificate
/// through the reader binary. The CLI does not link the reader; the check runs
/// where the certificate was made.
pub(crate) fn check_scope_command(args: &[String]) -> Result<ExitCode, String> {
    delegate_reader_op("--check-scope", args)
}

pub(crate) fn prose_rename_command(args: &[String]) -> Result<ExitCode, String> {
    delegate_reader_op("--rename", args)
}

pub(crate) fn modality_check_command(args: &[String]) -> Result<ExitCode, String> {
    delegate_reader_op("--modality-check", args)
}

pub(crate) fn policy_check_command(args: &[String]) -> Result<ExitCode, String> {
    delegate_reader_op("--policy-check", args)
}

fn delegate_reader_op(mode_flag: &str, args: &[String]) -> Result<ExitCode, String> {
    let reader = reader_binary().ok_or_else(|| {
        "cannot find `rheo-read`; set RHEO_READ_BIN or build the workspace".to_string()
    })?;
    let mut command = Command::new(reader);
    command.arg(mode_flag).args(args);
    let output = command
        .output()
        .map_err(|error| format!("rheo-read: {error}"))?;
    std::io::stdout()
        .write_all(&output.stdout)
        .map_err(|error| format!("stdout: {error}"))?;
    std::io::stderr()
        .write_all(&output.stderr)
        .map_err(|error| format!("stderr: {error}"))?;
    Ok(ExitCode::from(output.status.code().unwrap_or(3) as u8))
}

/// `check-reader <cert> --text <document>`: verify a source-attested reader
/// certificate against the exact text it was built from.
pub(crate) fn check_reader_command(args: &[String]) -> Result<ExitCode, String> {
    let mut text_path: Option<String> = None;
    let mut cert_path: Option<String> = None;
    let mut cache_dir: Option<String> = None;
    let mut json = false;
    let mut rebuild = false;
    let mut profile_dir: Option<String> = None;
    let mut roster: Option<String> = None;
    let mut wordnet: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--text" => {
                text_path = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--text` requires a document".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--cache-dir" => {
                cache_dir = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--cache-dir` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--rebuild" => {
                rebuild = true;
                index += 1;
            }
            "--profile" => {
                profile_dir = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--profile` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--roster" => {
                roster = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--roster` requires a TSV".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--wordnet" => {
                wordnet = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--wordnet` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            value if !value.starts_with("--") => {
                cert_path = Some(value.to_string());
                index += 1;
            }
            other => return Err(format!("unknown check-reader argument `{other}`")),
        }
    }
    let cert_path = cert_path.ok_or_else(|| "`check-reader` requires a certificate".to_string())?;
    let text_path = text_path.ok_or_else(|| "`check-reader` requires `--text`".to_string())?;
    let text = load_document(&text_path, cache_dir.as_deref(), false)?;
    let pages = parse_pages(&text);
    let pairs: Vec<(usize, String)> = pages
        .iter()
        .map(|page| (page.number, page.text.clone()))
        .collect();
    let input = fs::read_to_string(&cert_path).map_err(|error| format!("{cert_path}: {error}"))?;
    let certificate = reader_cert::Certificate::parse(&input)?;
    certificate.verify(&text, &pairs)?;
    if rebuild {
        if let Some(dir) = profile_dir {
            if certificate.kind != "profile" {
                return Err(format!(
                    "certificate kind `{}` is not a profile certificate",
                    certificate.kind
                ));
            }
            let profile = load_profile_dir(Path::new(&dir))?;
            let entities = load_entities(&profile.entities)?;
            let entity_map: BTreeMap<String, &Entity> = entities
                .iter()
                .map(|entity| (entity.id.clone(), entity))
                .collect();
            let events_path = profile
                .events
                .as_ref()
                .ok_or_else(|| "profile has no events.tsv".to_string())?;
            let attestations = load_events(events_path, profile.roles.as_ref(), &entity_map)?;
            let expected: BTreeMap<String, (String, usize, String, BTreeMap<String, String>)> =
                attestations
                    .iter()
                    .map(|attestation| {
                        (
                            attestation.id.clone(),
                            (
                                attestation.event.clone(),
                                attestation.page,
                                attestation.quote.clone(),
                                attestation.roles.clone(),
                            ),
                        )
                    })
                    .collect();
            let expected_entities: BTreeMap<String, String> = entities
                .iter()
                .map(|entity| (entity.id.clone(), entity.display.clone()))
                .collect();
            if certificate.entities != expected_entities {
                return Err("certificate entities differ from the profile".to_string());
            }
            if certificate.facts.len() != expected.len() {
                return Err("certificate fact count differs from the profile".to_string());
            }
            for fact in &certificate.facts {
                let Some(want) = expected.get(&fact.id) else {
                    return Err(format!("fact `{}` is not in the profile", fact.id));
                };
                if want.0 != fact.kind
                    || want.1 != fact.page
                    || want.2 != fact.quote
                    || want.3 != fact.roles
                {
                    return Err(format!("fact `{}` differs from the profile", fact.id));
                }
            }
            println!(
                "certificate: profile rebuilt ok ({} facts)",
                certificate.facts.len()
            );
        } else {
            if certificate.kind != "discovery" {
                return Err("pass `--profile DIR` for a profile certificate".to_string());
            }
            let reader = reader_binary()
                .ok_or_else(|| "cannot find `rheo-read`; set RHEO_READ_BIN".to_string())?;
            let wordnet = wordnet
                .or_else(|| find_lexicons().map(|(wordnet, _)| wordnet.display().to_string()))
                .ok_or_else(|| "`--rebuild` requires `--wordnet`".to_string())?;
            let mut command = Command::new(reader);
            command
                .arg("--check-cert")
                .arg(&cert_path)
                .arg("--text")
                .arg(&text_path)
                .arg("--wordnet")
                .arg(&wordnet);
            if let Some(roster) = &roster {
                command.arg("--roster").arg(roster);
            }
            let status = command
                .status()
                .map_err(|error| format!("rheo-read: {error}"))?;
            if !status.success() {
                return Err("certificate rebuild failed".to_string());
            }
        }
    }
    if json {
        println!(
            "{}",
            Json::object(vec![
                ("status", Json::string("ok")),
                ("facts", Json::number(certificate.facts.len())),
                (
                    "text_hash",
                    Json::string(format!("{:016x}", certificate.text_hash))
                ),
            ])
            .render()
        );
    } else {
        println!(
            "certificate: ok ({} facts, text {:016x})",
            certificate.facts.len(),
            certificate.text_hash
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn print_help() {
    print!(
        r#"usage: rheo-llm ask <source> "<question>" [-p "<question>" ...] [options]

A source is a document, folder, path glob, or library entry.

The document profile defines the supported relations, cues, roles, entities,
salience method, scope table, and labels. The CLI does not hard-code "main",
"death", or a relation name.

Options:
      --profile DIR      Profile directory (default: auto-detect by title)
      --against FILE     Validate the answer against a narrative .rhl
      --limit N          Entity proxy size (default: profile limit)
      --top N            Library candidates to show (default: 5; winner loads)
      --through-page N   Scope events through this page
      --through-scope ID Scope events through this profile scope
      --as-of N          Answer a state relation at page N (alive/dead)
      --json             Machine-readable answer: status, reason, rows
      --explain          Show profile, method, gate counts, refused candidates
      --why              Show why the first witness won (discovery/scope)
      --timeout SECS     Wall-clock budget for a repair
      --min-free-mb N     Refuse a repair below this free-space floor
      --discover         Delegate to no-profile document discovery (rheo-read)
      --overview         Show what the document holds and what can be asked
      --chapter N        Ask only within detected chapter N (discovery)
      --section N.M      Ask only within detected section N.M (discovery)
      --pages A-B        Ask only within a page range (discovery)
  -p, --question Q       Ask another question in the same invocation
      --what-if A        Retract `<event-id>=false` or derive `auto` from an
                         `if/suppose/had/without` prompt
      --refresh          Re-extract a PDF; ignore the text cache
      --cache-dir DIR    PDF text cache (default: XDG cache)
      --root DIR         Action plan sandbox root (default: .)
      --test proof       Assert the profile answer's source proof (always runs)
      --test support     Assert the profile answer's row support (always runs)
      --test FILE.json   Compare the answer against a golden JSON subset
      --answer-cert FILE Write a checkable answer certificate
      --constants FILE   Rust source for a cross-domain join
      --map FILE         `term<TAB>SYMBOL` map for a cross-domain join
      --allow-unsandboxed  Run without bwrap (explicit opt-out)
      --yes              Run an action plan without the [y/N] prompt
      --lexicon FILE     Lexicon for claims mode (.rhl input)
  -h, --help             Show this help

Smart source defaults:
  A document answers alone. A path glob or a library entry is a scope. A folder
  is a scope when the question starts with `any`/`all`; otherwise the best
  matching document loads. A multi-document scope answers `any` by default.
  The question itself may carry the quantifier:
    rheo-llm ask books "who was possessed?"   # `books` is a library entry
    rheo-llm ask "*.txt" "what is a shell?"
    rheo-llm ask books "does any of the books mention gold?"

Debugging overrides (not needed for normal use):
      --any / --all        Force the scope quantifier
      --scope-tag NAME     Force a library entry scope
      --roster FILE        Force an entity roster
      --retract ATOM       Branch: retract a ground atom
      --query-atom ATOM    Branch: answer a ground atom
      --cert FILE          Write a reader, branch, or scope certificate

Action prompts (create/make/write/cd/run/list files) are handled by the default
`agent` plugin: it prints a numbered bash plan, asks for approval, then runs it
in a sandbox and verifies the effects.

Profiles:
  corpora/profiles/<name>/profile.tsv
  A profile names its entities, events, relations, roles, scopes, and labels.
  Children of Dune is auto-detected. A document with no profile falls back to
  discovery, so `ask book.pdf "who died?"` works with no flags. Discovery
  finds WordNet/VerbNet from RHEO_LEXICONS, the current directory, or the
  checkout above the binary.

The answer is a cited table plus caveats. Entity rankings use the profile's
declared salience proxy. Relation rows are admitted only by source
attestation and carry their role bindings; absence is not evidence of absence.

Compaction (one law across logic, code, and prose):
  rheo-llm ask doc.md "summarize this file"        prose ledger-gated compaction
  rheo-llm ask doc.md --chapter 15 "compact this"  prose, chapter-scoped
  rheo-llm ask --root crates/foo "compact dead code"  Rust workspace audit
  rheo-llm ask --root crates/foo "compact dead code and save"  preview + save a copy
  rheo-llm ask --root crates/foo "compact dead code and overwrite"  apply + rheo undo
  rheo-llm ask src/lib.rs "what complexity can be reduced?"  one source file
  rheo-llm ask doc.txt "does the document match the code?" \
      --constants src/lib.rs --map map.tsv    join quantities to constants
  rheo-llm ask rules.rhl "simplify"                rule partition + condensed core
  rheo-llm simplify rules.rhl [-p "<atom>"] [--json]
  A code target never falls through to a book. `unparsed` prose and unwitnessed
  rules are reported, never called dead. Prose compaction keeps the claim,
  event, and numeric ledger unchanged; a cut without that witness is refused.

A scope query folds one question over a folder, path glob, or library entry.
The quantifier is usually already in the question; the flags force it when the
wording is unusual:
  rheo-llm ask books "who was possessed?"   # `books` is a library entry
  rheo-llm ask "*.txt" "what is a shell?"
  rheo-llm ask books "does any of the books mention gold?"

Debugging commands (a branch retracts one ground atom in a `.rheom` branch):
  rheo-llm ask doc.txt --retract "<atom>" --query-atom "<atom>" --cert branch.rheom
  rheo-llm branch-report doc.txt --retract "<atom>" --query-atom "<atom>" --out report.md --yes
  rheo-llm check-scope <scope.json> [--scope <dir|glob>]

With --json, evidence is a field, not prose: `rows` carries page, quote, id, and
proof, and is empty unless `status` is `answer`; `reason` explains `unknown` or
`refused`. Exit codes: 0 answer, 1 unknown or refused, 3 usage error.
"#
    );
}

enum ClaimsIntent {
    All,
    About(String),
}

fn ask_claims(options: &Options) -> Result<u8, String> {
    if options.test.is_some() {
        return Err(
            "`--test` applies to profile-ledger answers; claims answers do not carry it yet"
                .to_string(),
        );
    }
    let lexicon_path = options
        .lexicon
        .as_ref()
        .ok_or_else(|| "claims mode requires `--lexicon <file.lex>`".to_string())?;
    let intent = match parse_claims_intent(options.question()) {
        Ok(intent) => intent,
        Err(message) => return Ok(refuse(options, &message)),
    };
    let input = fs::read_to_string(&options.document)
        .map_err(|error| format!("{}: {error}", options.document))?;
    let program =
        parse_program(&input).map_err(|error| format!("{}: {error}", options.document))?;
    let knowledge = evaluate(&program)?;
    let lexicon_input =
        fs::read_to_string(lexicon_path).map_err(|error| format!("{lexicon_path}: {error}"))?;
    let lexicon =
        Lexicon::parse(&lexicon_input).map_err(|error| format!("{lexicon_path}: {error}"))?;

    let mut rows = Vec::new();
    for (atom, support) in knowledge.complex.iter() {
        if atom.pred != "asserts" || atom.args.len() != 2 {
            continue;
        }
        let sentence = match realize_answer(&lexicon, &knowledge, atom, usize::MAX) {
            Ok(Some(sentence)) => sentence,
            Ok(None) => {
                return Err(format!("no proof sentence for `{}`", atom.key()));
            }
            Err(error) => {
                return Err(format!("{}: {error}", atom.key()));
            }
        };
        if let ClaimsIntent::About(term) = &intent
            && !sentence.text.to_lowercase().contains(&term.to_lowercase())
        {
            continue;
        }
        let span = support
            .spans
            .first()
            .map(|span| span.source.to_string())
            .unwrap_or_default();
        rows.push((sentence.text, span));
    }
    rows.sort();
    if rows.is_empty() {
        println!("no claims matched `{}`", options.question());
        return Ok(1);
    }

    if options.json {
        let items = rows
            .iter()
            .map(|(claim, span)| {
                Json::object(vec![
                    ("claim", Json::string(claim)),
                    ("span", Json::string(span)),
                    ("status", Json::string("observed")),
                ])
            })
            .collect();
        println!(
            "{}",
            Json::object(vec![
                ("document", Json::string(&options.document)),
                ("question", Json::string(options.question())),
                ("plan", Json::Array(vec![Json::string("claims")])),
                ("claims", Json::Array(items)),
                (
                    "method",
                    Json::string("engine facts + lexicon phrases + source spans"),
                ),
            ])
            .render()
        );
    } else {
        println!("question: {}", options.question());
        println!("plan: claims (source-attested)");
        if options.explain {
            println!("method: engine `asserts` facts + lexicon phrases + source spans");
        }
        println!("\nclaims:");
        for (claim, span) in &rows {
            println!("  - {claim}  [@src(\"{span}\")]");
        }
    }
    Ok(0)
}

fn parse_claims_intent(question: &str) -> Result<ClaimsIntent, String> {
    let lower = question.to_lowercase();
    if let Some(index) = lower.find("about ") {
        let term = question[index + 6..]
            .trim()
            .trim_end_matches(['?', '.', '!'])
            .trim()
            .to_string();
        if term.is_empty() {
            return Err("`about` needs a term".to_string());
        }
        return Ok(ClaimsIntent::About(term));
    }
    if lower.contains("claim") || lower.contains("assert") {
        return Ok(ClaimsIntent::All);
    }
    Err("I can answer:\n  what are the main claims?\n  what does it say about <term>?".to_string())
}

pub(crate) fn load_document(
    path: &str,
    cache_dir: Option<&str>,
    refresh: bool,
) -> Result<String, String> {
    rheo_host::load_document(path, cache_dir.map(Path::new), &pdf_script_path(), refresh)
}

/// Markers that name a document inside the prompt itself.
const DOCUMENT_MARKERS: &[&str] = &[
    "use the document:",
    "using the document:",
    "from the document:",
    "use the file:",
    "using the file:",
    "from the file:",
    "in the file:",
    "use file:",
    "using file:",
    "from file:",
    "in file:",
    "the file:",
    "document:",
    "file:",
];

/// A document named in the prompt: `Use the file: ~/book.pdf` or a bare
/// existing path (`./book.pdf who was luke?`). The clause is removed from the
/// question, so the answer is about the question, not the path.
pub(crate) fn document_in_question(question: &str) -> Option<(PathBuf, String)> {
    marked_document(question).or_else(|| bare_document(question))
}

fn marked_document(question: &str) -> Option<(PathBuf, String)> {
    let lower = question.to_ascii_lowercase();
    let (start, marker_len) = DOCUMENT_MARKERS
        .iter()
        .filter_map(|marker| lower.find(marker).map(|at| (at, marker.len())))
        .filter(|(at, _)| {
            question[..*at]
                .chars()
                .next_back()
                .is_none_or(|ch| !ch.is_alphanumeric())
        })
        .min_by_key(|(at, _)| *at)?;
    let after_marker = start + marker_len;
    let rest = question[after_marker..].trim_start();
    let trimmed = question[after_marker..].len() - rest.len();
    let (path, consumed) = document_path(rest)?;
    let end = after_marker + trimmed + consumed;
    Some((path, without_clause(question, start, end)))
}

/// A bare existing document path anywhere in the prompt. The longest path
/// ending at a document extension wins, so spaces inside a path are kept.
fn bare_document(question: &str) -> Option<(PathBuf, String)> {
    let lower = question.to_ascii_lowercase();
    let mut ends: Vec<usize> = Vec::new();
    for extension in ["pdf", "txt", "markdown", "md"] {
        let needle = format!(".{extension}");
        for (at, _) in lower.match_indices(&needle) {
            let end = at + needle.len();
            let after = lower[end..].chars().next();
            if after.is_none_or(|ch| !ch.is_alphanumeric()) && !ends.contains(&end) {
                ends.push(end);
            }
        }
    }
    ends.sort_unstable();
    for end in ends {
        let mut starts: Vec<usize> = question[..end]
            .char_indices()
            .filter(|(_, ch)| ch.is_whitespace() || matches!(ch, '"' | '\'' | '(' | '['))
            .map(|(at, ch)| at + ch.len_utf8())
            .collect();
        starts.insert(0, 0);
        for start in starts {
            let path = expand_document_path(question[start..end].trim());
            if is_document_file(&path) {
                return Some((path, without_clause(question, start, end)));
            }
        }
    }
    None
}

/// The longest prefix of `text` that names an existing document, with the byte
/// length consumed. The path may contain escaped or plain spaces.
fn document_path(text: &str) -> Option<(PathBuf, usize)> {
    let mut ends: Vec<usize> = text.match_indices(' ').map(|(at, _)| at).collect();
    ends.push(text.len());
    for end in ends.into_iter().rev() {
        let path = expand_document_path(&text[..end]);
        if is_document_file(&path) || is_ledger_file(&path) {
            return Some((path, end));
        }
    }
    None
}

/// `\ ` → ` `, a leading `~` → `$HOME`, and matching quotes removed.
fn expand_document_path(raw: &str) -> PathBuf {
    let mut text = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next() {
                text.push(next);
            }
        } else {
            text.push(ch);
        }
    }
    let text = text.trim();
    let text = text
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .or_else(|| {
            text.strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
        })
        .unwrap_or(text);
    if let Some(rest) = text.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(text)
}

/// A reader document: PDF, text, or Markdown. A `.rhl` is a program by default.
pub(crate) fn is_document_file(path: &Path) -> bool {
    has_extension(path, &["pdf", "txt", "md", "markdown"])
}

fn is_ledger_file(path: &Path) -> bool {
    has_extension(path, &["rhl"])
}

fn has_extension(path: &Path, known: &[&str]) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                known
                    .iter()
                    .any(|candidate| extension.eq_ignore_ascii_case(candidate))
            })
}

/// Remove a document clause and the joiners left behind.
fn without_clause(question: &str, start: usize, end: usize) -> String {
    let before = question[..start].trim_end_matches([' ', '\t', '"', '\'', ',', ';', ':']);
    let after = question[end..].trim_start_matches([' ', '\t', '"', '\'', ',', ';', ':', '.']);
    tidy_question(&format!("{before} {after}"))
}

/// Drop the joiners left behind when a document clause is removed.
fn tidy_question(text: &str) -> String {
    let mut out = text.trim().to_string();
    loop {
        let lower = out.to_ascii_lowercase();
        let prefix_len = [
            "using ", "from ", "in ", "and ", "then ", ", ", "; ", ". ", "? ",
        ]
        .iter()
        .find_map(|prefix| lower.starts_with(prefix).then_some(prefix.len()));
        match prefix_len {
            Some(len) => out = out[len..].trim_start().to_string(),
            None => return out,
        }
    }
}

fn pdf_script_path() -> PathBuf {
    std::env::var_os("RHEO_PDF_SCRIPT")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::workspace_root().join("scripts/pdf-to-text.sh"))
}

fn is_markdown_page_break(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.eq_ignore_ascii_case("<!-- page break -->")
        || trimmed.eq_ignore_ascii_case("<!--page break-->")
}

fn split_markdown_page_breaks(text: &str) -> Vec<&str> {
    let mut chunks = Vec::new();
    let mut start = 0usize;
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        let line_no_nl = line
            .strip_suffix('\n')
            .unwrap_or(line)
            .trim_end_matches('\r');
        if is_markdown_page_break(line_no_nl) {
            chunks.push(&text[start..offset]);
            start = offset + line.len();
        }
        offset += line.len();
    }
    if start <= text.len() {
        chunks.push(&text[start..]);
    }
    chunks
}

pub(crate) fn parse_pages(text: &str) -> Vec<Page> {
    let mut pages = Vec::new();
    let mut next = 1usize;
    for ff_chunk in text.split('\u{c}') {
        for chunk in split_markdown_page_breaks(ff_chunk) {
            let chunk = chunk.trim_start_matches('\n');
            let (number, body) = match chunk.strip_prefix("=== page ") {
                Some(rest) => match rest.find(" ===") {
                    Some(end) => {
                        let number = rest[..end].trim().parse().unwrap_or(next);
                        (number, &rest[end + 4..])
                    }
                    None => (next, chunk),
                },
                None => (next, chunk),
            };
            let body = body
                .lines()
                .filter(|line| {
                    let trimmed = line.trim();
                    !trimmed.starts_with("file:///") && !is_markdown_page_break(trimmed)
                })
                .collect::<Vec<_>>()
                .join("\n");
            if !body.trim().is_empty() {
                pages.push(Page { number, text: body });
                next = number + 1;
            }
        }
    }
    pages
}

fn load_entities(path: &Path) -> Result<Vec<Entity>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut entities = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 3 {
            return Err(format!(
                "{}:{}: expected id, display name, aliases",
                path.display(),
                index + 1
            ));
        }
        let id = fields[0].trim();
        let display = fields[1].trim();
        if id.is_empty() || display.is_empty() {
            return Err(format!(
                "{}:{}: empty entity id or display name",
                path.display(),
                index + 1
            ));
        }
        if !seen.insert(id.to_string()) {
            return Err(format!(
                "{}:{}: duplicate entity `{id}`",
                path.display(),
                index + 1
            ));
        }
        let mut aliases = Vec::new();
        for alias in fields[2].split('|') {
            let tokens = tokens(alias);
            if !tokens.is_empty() && !aliases.contains(&tokens) {
                aliases.push(tokens);
            }
        }
        if aliases.is_empty() {
            return Err(format!(
                "{}:{}: entity `{id}` has no alias",
                path.display(),
                index + 1
            ));
        }
        aliases.sort_by(|left, right| right.len().cmp(&left.len()).then_with(|| left.cmp(right)));
        entities.push(Entity {
            id: id.to_string(),
            display: display.to_string(),
            aliases,
        });
    }
    Ok(entities)
}

fn build_aliases(entities: &[Entity]) -> Vec<(String, Vec<String>)> {
    let mut aliases = Vec::new();
    for entity in entities {
        // The display name is a surface too: `Paul Atreides` must match even
        // when the roster's aliases are only `Paul`.
        let display = tokens(&entity.display);
        if !display.is_empty() {
            aliases.push((entity.id.clone(), display));
        }
        for alias in &entity.aliases {
            aliases.push((entity.id.clone(), alias.clone()));
        }
    }
    aliases.sort_by(|left, right| {
        right
            .1
            .len()
            .cmp(&left.1.len())
            .then_with(|| left.0.cmp(&right.0))
            .then_with(|| left.1.cmp(&right.1))
    });
    aliases
}

fn mention_counts(tokens: &[String], aliases: &[(String, Vec<String>)]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    let mut index = 0usize;
    while index < tokens.len() {
        let mut matched = false;
        for (id, alias) in aliases {
            if tokens[index..].starts_with(alias) {
                *counts.entry(id.clone()).or_insert(0) += 1;
                index += alias.len();
                matched = true;
                break;
            }
        }
        if !matched {
            index += 1;
        }
    }
    counts
}

fn load_events(
    path: &Path,
    roles_path: Option<&PathBuf>,
    entities: &BTreeMap<String, &Entity>,
) -> Result<Vec<Attestation>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut events = Vec::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 {
            return Err(format!(
                "{}:{}: expected id, event, page, quote",
                path.display(),
                index + 1
            ));
        }
        let id = fields[0].trim();
        let event = fields[1].trim();
        if id.is_empty() {
            return Err(format!("{}:{}: empty event id", path.display(), index + 1));
        }
        if events.iter().any(|event: &Attestation| event.id == id) {
            return Err(format!(
                "{}:{}: duplicate event id `{id}`",
                path.display(),
                index + 1
            ));
        }
        if event.is_empty() {
            return Err(format!(
                "{}:{}: empty event type",
                path.display(),
                index + 1
            ));
        }
        let page: usize = fields[2]
            .trim()
            .parse()
            .map_err(|_| format!("{}:{}: invalid page", path.display(), index + 1))?;
        let quote = fields[3].trim();
        if quote.is_empty() {
            return Err(format!(
                "{}:{}: empty event quote",
                path.display(),
                index + 1
            ));
        }
        events.push(Attestation {
            id: id.to_string(),
            event: event.to_string(),
            page,
            quote: quote.to_string(),
            roles: BTreeMap::new(),
        });
    }
    if let Some(roles_path) = roles_path {
        let roles = fs::read_to_string(roles_path)
            .map_err(|error| format!("{}: {error}", roles_path.display()))?;
        for (index, raw) in roles.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() != 3 {
                return Err(format!(
                    "{}:{}: expected event, role, entity",
                    roles_path.display(),
                    index + 1
                ));
            }
            let event_id = fields[0].trim();
            let role = fields[1].trim();
            let entity = fields[2].trim();
            if event_id.is_empty() || role.is_empty() {
                return Err(format!(
                    "{}:{}: empty event or role",
                    roles_path.display(),
                    index + 1
                ));
            }
            if !entities.contains_key(entity) {
                return Err(format!(
                    "{}:{}: unknown entity `{entity}`",
                    roles_path.display(),
                    index + 1
                ));
            }
            let attestation = events
                .iter_mut()
                .find(|event| event.id == event_id)
                .ok_or_else(|| {
                    format!(
                        "{}:{}: unknown event `{event_id}`",
                        roles_path.display(),
                        index + 1
                    )
                })?;
            if attestation
                .roles
                .insert(role.to_string(), entity.to_string())
                .is_some()
            {
                return Err(format!(
                    "{}:{}: duplicate role `{role}` for event `{event_id}`",
                    roles_path.display(),
                    index + 1
                ));
            }
        }
    }
    Ok(events)
}

fn load_scenes(path: &Path) -> Result<Vec<Scene>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut scenes = Vec::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 {
            return Err(format!(
                "{}:{}: expected scene, order, start page, end page",
                path.display(),
                index + 1
            ));
        }
        let id = fields[0].trim();
        let order: usize = fields[1]
            .trim()
            .parse()
            .map_err(|_| format!("{}:{}: invalid scene order", path.display(), index + 1))?;
        let start: usize = fields[2]
            .trim()
            .parse()
            .map_err(|_| format!("{}:{}: invalid start page", path.display(), index + 1))?;
        let end: usize = fields[3]
            .trim()
            .parse()
            .map_err(|_| format!("{}:{}: invalid end page", path.display(), index + 1))?;
        if id.is_empty() || start == 0 || end < start {
            return Err(format!(
                "{}:{}: invalid scene bounds",
                path.display(),
                index + 1
            ));
        }
        if let Some(previous) = scenes.last() {
            let previous: &Scene = previous;
            if order <= previous.order || start <= previous.start {
                return Err(format!(
                    "{}:{}: scenes must be ordered and non-overlapping",
                    path.display(),
                    index + 1
                ));
            }
        }
        scenes.push(Scene {
            id: id.to_string(),
            order,
            start,
            end,
        });
    }
    if scenes.is_empty() {
        return Err(format!("{}: no scenes", path.display()));
    }
    Ok(scenes)
}

fn determine_end_page(
    options: &Options,
    scenes: Option<&[Scene]>,
    last_page: usize,
) -> Result<usize, String> {
    if let Some(page) = options.through_page {
        if page > last_page {
            return Err(format!(
                "`--through-page {page}` is beyond the document's last page {last_page}"
            ));
        }
        return Ok(page);
    }
    if let Some(id) = &options.through_scope {
        let scenes = scenes
            .ok_or_else(|| "`--through-scope` requires a profile with a scope table".to_string())?;
        let scene = scenes
            .iter()
            .find(|scene| &scene.id == id)
            .ok_or_else(|| format!("unknown scope `{id}`"))?;
        return Ok(scene.end);
    }
    Ok(scenes
        .and_then(|scenes| scenes.last())
        .map(|scene| scene.end)
        .unwrap_or(last_page))
}

#[allow(clippy::too_many_arguments)]
fn validate_narrative(
    path: &Path,
    entities: &[EntityRow],
    characters: &[Entity],
    characters_by_id: &BTreeMap<String, &Entity>,
    events_path: Option<&Path>,
    roles_path: Option<&PathBuf>,
    event_rows: &[EventRow],
    scenes: Option<&[Scene]>,
    scope: &Scope,
    queries: &[Query],
) -> Result<(), String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let program = parse_program(&input).map_err(|error| format!("{}: {error}", path.display()))?;
    let knowledge = evaluate(&program)?;
    let attestations = match events_path {
        Some(events_path) => Some(load_events(events_path, roles_path, characters_by_id)?),
        None => None,
    };
    let mut roster = BTreeSet::new();
    let mut displays = BTreeMap::new();
    let mut mentions = BTreeMap::new();
    let mut scene_order = BTreeMap::new();
    let mut scene_pages = BTreeMap::new();
    let mut coverage = BTreeMap::new();
    let mut events: BTreeMap<String, EventData> = BTreeMap::new();
    for (atom, _) in knowledge.complex.iter() {
        match atom.pred.as_str() {
            "entity" if atom.args.len() == 1 => {
                roster.insert(atom.args[0].clone());
            }
            "display" if atom.args.len() == 2 => {
                displays.insert(atom.args[0].clone(), atom.args[1].clone());
            }
            "mention" if atom.args.len() == 2 => {
                let count = parse_count(&atom.args[1], path)?;
                mentions.insert(atom.args[0].clone(), count);
            }
            "scene" if atom.args.len() == 1 => {
                scene_order.entry(atom.args[0].clone()).or_insert(0);
            }
            "scene_order" if atom.args.len() == 2 => {
                let order = parse_count(&atom.args[1], path)?;
                scene_order.insert(atom.args[0].clone(), order);
            }
            "scene_pages" if atom.args.len() == 3 => {
                let start = parse_count(&atom.args[1], path)?;
                let end = parse_count(&atom.args[2], path)?;
                scene_pages.insert(atom.args[0].clone(), (start, end));
            }
            "event" if atom.args.len() == 1 => {
                events.entry(atom.args[0].clone()).or_insert_with(|| {
                    (
                        String::new(),
                        0,
                        String::new(),
                        0,
                        String::new(),
                        BTreeMap::new(),
                    )
                });
            }
            "event_kind" if atom.args.len() == 2 => {
                events.entry(atom.args[0].clone()).or_default().0 = atom.args[1].clone();
            }
            "event_page" if atom.args.len() == 2 => {
                events.entry(atom.args[0].clone()).or_default().1 =
                    parse_count(&atom.args[1], path)?;
            }
            "event_scene" if atom.args.len() == 2 => {
                events.entry(atom.args[0].clone()).or_default().2 = atom.args[1].clone();
            }
            "event_order" if atom.args.len() == 2 => {
                events.entry(atom.args[0].clone()).or_default().3 =
                    parse_count(&atom.args[1], path)?;
            }
            "event_quote" if atom.args.len() == 2 => {
                events.entry(atom.args[0].clone()).or_default().4 = atom.args[1].clone();
            }
            "event_role" if atom.args.len() == 3 => {
                events
                    .entry(atom.args[0].clone())
                    .or_default()
                    .5
                    .insert(atom.args[1].clone(), atom.args[2].clone());
            }
            "coverage" if atom.args.len() == 2 => {
                coverage.insert(atom.args[0].clone(), parse_count(&atom.args[1], path)?);
            }
            _ => {}
        }
    }

    expect_count(&coverage, "entity", characters.len(), path)?;
    expect_count(&coverage, "event", events.len(), path)?;
    if let Some(scenes) = scenes {
        expect_count(&coverage, "scene", scenes.len(), path)?;
    }
    if roster.len() != characters.len() {
        return Err(format!(
            "{}: roster has {} entities, profile has {}",
            path.display(),
            roster.len(),
            characters.len()
        ));
    }
    for character in characters {
        if !roster.contains(&character.id) {
            return Err(format!(
                "{}: roster is missing entity `{}`",
                path.display(),
                character.id
            ));
        }
        if displays.get(&character.id) != Some(&character.display) {
            return Err(format!(
                "{}: display mismatch for `{}`",
                path.display(),
                character.id
            ));
        }
        let expected = entities
            .iter()
            .find(|row| row.id == character.id)
            .map(|row| row.mentions)
            .unwrap_or(0);
        let actual = mentions.get(&character.id).copied().unwrap_or(0);
        if actual != expected {
            return Err(format!(
                "{}: mention mismatch for `{}`: corpus {actual}, ask {expected}",
                path.display(),
                character.id
            ));
        }
    }
    for (id, (kind, page, scene, order, quote, roles)) in &events {
        if kind.is_empty() || *page == 0 || scene.is_empty() || quote.is_empty() || roles.is_empty()
        {
            return Err(format!("{}: incomplete event `{id}`", path.display()));
        }
        if *order == 0 {
            return Err(format!("{}: event `{id}` has no order", path.display()));
        }
    }
    if let Some(scenes) = scenes {
        if scene_order.len() != scenes.len() {
            return Err(format!(
                "{}: scene count mismatch: corpus {}, profile {}",
                path.display(),
                scene_order.len(),
                scenes.len()
            ));
        }
        for scene in scenes {
            if scene_order.get(&scene.id) != Some(&scene.order) {
                return Err(format!(
                    "{}: scene order mismatch for `{}`",
                    path.display(),
                    scene.id
                ));
            }
            if scene_pages.get(&scene.id) != Some(&(scene.start, scene.end)) {
                return Err(format!(
                    "{}: scene pages mismatch for `{}`",
                    path.display(),
                    scene.id
                ));
            }
        }
    }

    if let Some(attestations) = &attestations {
        let expected: BTreeMap<String, EventData> = attestations
            .iter()
            .map(|attestation| {
                let (scene, order) = scenes
                    .and_then(|scenes| scene_for_page(scenes, attestation.page))
                    .map(|scene| (scene.id.clone(), scene.order))
                    .unwrap_or_default();
                (
                    attestation.id.clone(),
                    (
                        attestation.event.clone(),
                        attestation.page,
                        scene,
                        order,
                        attestation.quote.clone(),
                        attestation.roles.clone(),
                    ),
                )
            })
            .collect();
        if expected != events {
            let missing: Vec<_> = expected
                .iter()
                .filter(|(id, data)| events.get(*id) != Some(*data))
                .map(|(id, _)| id)
                .collect();
            let extra: Vec<_> = events
                .keys()
                .filter(|id| !expected.contains_key(*id))
                .collect();
            return Err(format!(
                "{}: event mismatch against profile; missing or wrong {:?}; extra {:?}",
                path.display(),
                missing,
                extra
            ));
        }
    }

    for query in queries {
        let Query::Relation(query) = query else {
            continue;
        };
        let expected: BTreeSet<(String, String, usize, String, usize, String)> = events
            .values()
            .filter(|(kind, page, _, _, _, _)| {
                kind == &query.relation && *page >= scope.start_page && *page <= scope.end_page
            })
            .filter(|(_, _, _, _, _, roles)| {
                query
                    .filter
                    .as_ref()
                    .is_none_or(|(role, entity)| roles.get(role) == Some(entity))
            })
            .filter_map(|(kind, page, scene, order, quote, roles)| {
                roles.get(&query.role).map(|entity| {
                    (
                        entity.clone(),
                        kind.clone(),
                        *page,
                        scene.clone(),
                        *order,
                        quote.clone(),
                    )
                })
            })
            .collect();
        let actual: BTreeSet<(String, String, usize, String, usize, String)> =
            selected_events(event_rows, query, scope)
                .into_iter()
                .filter_map(|row| {
                    row.roles.get(&query.role).map(|entity| {
                        (
                            entity.clone(),
                            row.event.clone(),
                            row.page,
                            row.scene.clone(),
                            row.order,
                            row.quote.clone(),
                        )
                    })
                })
                .collect();
        if actual != expected {
            let missing: Vec<_> = expected.difference(&actual).collect();
            let extra: Vec<_> = actual.difference(&expected).collect();
            return Err(format!(
                "{}: event mismatch for `{}`; missing {:?}; extra {:?}",
                path.display(),
                query.relation,
                missing,
                extra
            ));
        }
    }
    Ok(())
}

fn parse_count(value: &str, path: &Path) -> Result<usize, String> {
    value
        .parse()
        .map_err(|_| format!("{}: invalid count `{value}`", path.display()))
}

fn expect_count(
    coverage: &BTreeMap<String, usize>,
    kind: &str,
    expected: usize,
    path: &Path,
) -> Result<(), String> {
    match coverage.get(kind) {
        Some(actual) if *actual == expected => Ok(()),
        Some(actual) => Err(format!(
            "{}: coverage {kind}={actual}, expected {expected}",
            path.display()
        )),
        None => Err(format!("{}: missing coverage({kind})", path.display())),
    }
}

fn scene_for_page(scenes: &[Scene], page: usize) -> Option<&Scene> {
    scenes
        .iter()
        .find(|scene| scene.start <= page && page <= scene.end)
}

fn verify_events(
    pages: &[Page],
    attestations: &[Attestation],
    entities: &BTreeMap<String, &Entity>,
    relations: &[Relation],
) -> Result<Vec<VerifiedEvent>, String> {
    let mut rows = Vec::new();
    for event in attestations {
        let page = pages
            .iter()
            .find(|page| page.number == event.page)
            .ok_or_else(|| format!("event attestation: page {} not found", event.page))?;
        let sentence = find_sentence(&page.text, &event.quote).ok_or_else(|| {
            format!(
                "event attestation for `{}` not found on page {}: {}",
                event.id, event.page, event.quote
            )
        })?;
        let relation = relations
            .iter()
            .find(|relation| relation.id == event.event)
            .ok_or_else(|| {
                format!(
                    "event `{}` has undeclared relation `{}`",
                    event.id, event.event
                )
            })?;
        // A declared event is evidence for its relation only when the cited
        // sentence contains one of that relation's cues. A physical-impact
        // sentence (`Namri's body hit him`) is not a death cue; refusing here
        // keeps weak evidence out of every answer that reads this ledger.
        if !quote_has_cue(&event.quote, relation) {
            return Err(format!(
                "event `{}` ({}): quote cites no {} cue: {}",
                event.id, event.event, event.event, event.quote
            ));
        }
        let primary = relation
            .roles
            .first()
            .ok_or_else(|| format!("relation `{}` has no roles", relation.id))?;
        let entity_id = event
            .roles
            .get(primary)
            .ok_or_else(|| format!("event `{}` has no `{primary}` role", event.id))?;
        let entity = entities
            .get(entity_id)
            .ok_or_else(|| format!("unknown entity `{entity_id}`"))?;
        rows.push(VerifiedEvent {
            id: event.id.clone(),
            event: event.event.clone(),
            display: entity.display.clone(),
            page: event.page,
            quote: event.quote.clone(),
            sentence,
        });
    }
    rows.sort_by(|left, right| {
        left.page
            .cmp(&right.page)
            .then_with(|| left.display.cmp(&right.display))
    });
    rows.dedup_by(|left, right| {
        left.id == right.id
            && left.event == right.event
            && left.page == right.page
            && left.quote == right.quote
    });
    Ok(rows)
}

fn quote_has_cue(quote: &str, relation: &Relation) -> bool {
    let haystack = normalize(quote);
    relation.cues.iter().any(|cue| cue_in_quote(&haystack, cue))
}

/// Whole-word cue containment; a multi-word cue matches its normalized phrase.
fn cue_in_quote(haystack: &str, cue: &str) -> bool {
    let needle = normalize(cue);
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    let mut start = 0usize;
    while let Some(at) = haystack[start..].find(&needle) {
        let abs = start + at;
        let end = abs + needle.len();
        let left = haystack[..abs].chars().next_back();
        let right = haystack[end..].chars().next();
        let left_ok = left.is_none_or(|ch| !ch.is_alphanumeric());
        let right_ok = right.is_none_or(|ch| !ch.is_alphanumeric());
        if left_ok && right_ok {
            return true;
        }
        start = abs + needle.len();
    }
    false
}

fn find_sentence(text: &str, quote: &str) -> Option<String> {
    let quote = normalize(quote);
    sentences(text)
        .into_iter()
        .find(|sentence| normalize(sentence).contains(&quote))
}

fn event_candidates(
    pages: &[Page],
    aliases: &[(String, Vec<String>)],
    entities: &BTreeMap<String, &Entity>,
    relations: &[Relation],
    event_types: &[String],
) -> Vec<Candidate> {
    let filters = [
        "if ",
        "would ",
        "could ",
        "might ",
        "perhaps",
        "maybe",
        "reported",
        "announced",
        "believe",
        "think",
        "seemed",
        "pretend",
        "mock",
        "vision",
        "dream",
        "threat",
        "test",
    ];
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for page in pages {
        for sentence in sentences(&page.text) {
            let normalized = normalize(&sentence);
            if filters.iter().any(|filter| normalized.contains(filter)) {
                continue;
            }
            let words = tokens(&sentence);
            let mut found = Vec::new();
            let mut index = 0usize;
            while index < words.len() {
                let mut matched = false;
                for (id, alias) in aliases {
                    if words[index..].starts_with(alias) {
                        if !found.contains(id) {
                            found.push(id.clone());
                        }
                        index += alias.len();
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    index += 1;
                }
            }
            if found.is_empty() {
                continue;
            }
            for event in event_types {
                let Some(relation) = relations.iter().find(|relation| &relation.id == event) else {
                    continue;
                };
                let cues = &relation.cues;
                if !contains_cue(&words, cues) {
                    continue;
                }
                for id in &found {
                    let key = (id.clone(), event.clone(), page.number, sentence.clone());
                    if !seen.insert(key) {
                        continue;
                    }
                    if let Some(entity) = entities.get(id) {
                        out.push(Candidate {
                            id: String::new(),
                            event: event.clone(),
                            display: entity.display.clone(),
                            page: page.number,
                            sentence: sentence.clone(),
                            source: CandidateSource::Pattern(format!("{event}-cue")),
                            evidence: sentence.clone(),
                        });
                    }
                }
            }
        }
    }
    out.sort_by(|left, right| {
        left.page
            .cmp(&right.page)
            .then_with(|| left.display.cmp(&right.display))
    });
    out.truncate(80);
    out
}

fn gate_events(
    candidates: Vec<Candidate>,
    attestations: &[Attestation],
    scenes: Option<&[Scene]>,
    end_page: usize,
    event_types: &[String],
) -> (Vec<EventRow>, Vec<RejectedCandidate>, usize) {
    let mut admitted: BTreeMap<(String, String, usize, String), EventRow> = BTreeMap::new();
    let mut refused = Vec::new();
    let mut out_of_scope = 0usize;
    for candidate in candidates {
        if !event_types.contains(&candidate.event) {
            continue;
        }
        match gate(&candidate, attestations, end_page) {
            GateDecision::Admitted { quote } => {
                let Some(attestation) = attestations.iter().find(|attestation| {
                    attestation.event == candidate.event
                        && attestation.page == candidate.page
                        && normalize(&candidate.sentence).contains(&normalize(&attestation.quote))
                }) else {
                    continue;
                };
                let (scene, order) = scenes
                    .and_then(|scenes| scene_for_page(scenes, candidate.page))
                    .map(|scene| (scene.id.clone(), scene.order))
                    .unwrap_or_default();
                admitted
                    .entry((
                        attestation.id.clone(),
                        candidate.event.clone(),
                        candidate.page,
                        quote.clone(),
                    ))
                    .or_insert_with(|| EventRow {
                        id: attestation.id.clone(),
                        event: candidate.event,
                        page: candidate.page,
                        quote,
                        sentence: candidate.sentence,
                        scene,
                        order,
                        roles: attestation.roles.clone(),
                    });
            }
            GateDecision::Refused { reason } => {
                if candidate.source != CandidateSource::Attestation {
                    refused.push(RejectedCandidate { candidate, reason });
                }
            }
            GateDecision::OutOfScope { .. } => out_of_scope += 1,
        }
    }
    refused.sort_by(|left, right| {
        left.candidate
            .page
            .cmp(&right.candidate.page)
            .then_with(|| left.candidate.display.cmp(&right.candidate.display))
    });
    refused.dedup_by(|left, right| {
        left.candidate.id == right.candidate.id
            && left.candidate.event == right.candidate.event
            && left.candidate.page == right.candidate.page
            && left.candidate.sentence == right.candidate.sentence
    });
    refused.truncate(40);
    let mut rows: Vec<EventRow> = admitted.into_values().collect();
    rows.sort_by(|left, right| {
        left.page
            .cmp(&right.page)
            .then_with(|| left.id.cmp(&right.id))
    });
    (rows, refused, out_of_scope)
}

/// The first page and sentence that names the entity. Mention counts are
/// whole-document; the row still needs one citable page.
fn first_mention(pages: &[Page], entity: &Entity) -> Option<(usize, String)> {
    for page in pages {
        for sentence in sentences(&page.text) {
            if mentions_entity(&sentence, entity) {
                return Some((page.number, sentence));
            }
        }
    }
    None
}

fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut iter = text.char_indices().peekable();
    while let Some((index, ch)) = iter.next() {
        if matches!(ch, '.' | '!' | '?') {
            let next = iter.peek().map(|(_, next)| *next);
            if next.is_none() || next.is_some_and(char::is_whitespace) {
                let sentence = text[start..=index].trim();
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

/// A capitalised name the document does not know. It is either a typo or
/// another document; either way it must not be silently ignored, because that
/// would answer a cross-document question from this document's rows.
fn foreign_name(
    question: &str,
    profile: &Profile,
    aliases: &[(String, Vec<String>)],
) -> Option<String> {
    const FUNCTION: &[&str] = &[
        "who", "whom", "whose", "what", "which", "how", "many", "much", "when", "where", "why",
        "did", "does", "do", "was", "were", "is", "are", "the", "a", "an", "in", "on", "at", "by",
        "of", "to", "for", "from", "with", "this", "that", "these", "those", "and", "or", "but",
        "if", "then", "than", "as", "it", "its", "he", "she", "they", "them", "his", "her",
        "their", "we", "our", "you", "your", "my", "i", "chapter", "section", "part", "page",
        "pages", "book", "file", "document", "paper", "text", "confirm", "true",
    ];
    let mut known: BTreeSet<String> = tokens(&profile.title).into_iter().collect();
    for (_, alias) in aliases {
        // `Paul Atreides` is two known words, not one foreign phrase.
        for phrase in alias {
            known.extend(tokens(phrase));
        }
    }
    for word in question.split_whitespace() {
        let word = word.trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '\'' && ch != '-');
        if word.is_empty() || !word.chars().next().is_some_and(char::is_uppercase) {
            continue;
        }
        let lower = word.to_lowercase();
        let lower = lower
            .strip_suffix("'s")
            .or_else(|| lower.strip_suffix("’s"))
            .unwrap_or(&lower);
        if FUNCTION.contains(&lower) || known.contains(lower) {
            continue;
        }
        return Some(word.to_string());
    }
    None
}

fn transposed_entity(name: &str, entities: &[Entity]) -> Option<String> {
    let mut found: Vec<String> = Vec::new();
    for entity in entities {
        let near = std::iter::once(entity.display.clone())
            .chain(entity.aliases.iter().map(|alias| alias.join(" ")))
            .any(|surface| rheo_reason::typo::adjacent_transposition(name, &surface));
        if near && !found.contains(&entity.display) {
            found.push(entity.display.clone());
        }
    }
    (found.len() == 1).then(|| found.remove(0))
}

fn tokens(text: &str) -> Vec<String> {
    normalize(text)
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn relation_label<'a>(profile: &'a Profile, id: &'a str) -> &'a str {
    profile
        .relations
        .iter()
        .find(|relation| relation.id == id)
        .map(|relation| relation.label.as_str())
        .unwrap_or(id)
}

fn entity_display(entities: &[Entity], id: &str) -> String {
    entities
        .iter()
        .find(|entity| entity.id == id)
        .map(|entity| entity.display.clone())
        .unwrap_or_else(|| id.to_string())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Compare {
    Gt,
    Lt,
    Ge,
    Le,
    Eq,
}

impl Compare {
    fn symbol(self) -> &'static str {
        match self {
            Compare::Gt => ">",
            Compare::Lt => "<",
            Compare::Ge => ">=",
            Compare::Le => "<=",
            Compare::Eq => "==",
        }
    }

    fn holds(self, attested: u128, limit: u128) -> bool {
        match self {
            Compare::Gt => attested > limit,
            Compare::Lt => attested < limit,
            Compare::Ge => attested >= limit,
            Compare::Le => attested <= limit,
            Compare::Eq => attested == limit,
        }
    }
}

/// `more than N`, `fewer than N`, `at least N`, `at most N`, `exactly N`.
fn threshold_cue(question: &str) -> Option<(Compare, u128)> {
    let words = tokens(question);
    for (index, word) in words.iter().enumerate() {
        let at = |offset: usize| words.get(index + offset).map(String::as_str);
        let before = |offset: usize| {
            index
                .checked_sub(offset)
                .and_then(|position| words.get(position))
                .map(String::as_str)
        };
        let (compare, offset) = match word.as_str() {
            "more" if at(1) == Some("than") => (Compare::Gt, 2),
            "less" | "fewer" if at(1) == Some("than") => (Compare::Lt, 2),
            "least" if before(1) == Some("at") => (Compare::Ge, 1),
            "most" if before(1) == Some("at") => (Compare::Le, 1),
            "exactly" => (Compare::Eq, 1),
            _ => continue,
        };
        if let Some(limit) = at(offset).and_then(|value| value.parse::<u128>().ok()) {
            return Some((compare, limit));
        }
    }
    None
}

/// The earliest page only, when the question asks for `first`.
fn narrow_first(selected: Vec<&EventRow>, first: bool) -> (Vec<&EventRow>, Option<usize>) {
    if !first {
        return (selected, None);
    }
    let Some(page) = selected.iter().map(|row| row.page).min() else {
        return (selected, None);
    };
    (
        selected
            .into_iter()
            .filter(|row| row.page == page)
            .collect(),
        Some(page),
    )
}

/// `who died first?` asks for the earliest page, not every row.
fn asks_first(question: &str) -> bool {
    question
        .trim_end_matches(['?', '.', '!'])
        .split_whitespace()
        .next_back()
        == Some("first")
}

/// The same answer entity in a later event, inside the scope. Worded as
/// activity: a mention is not a recovery and is not claimed as one.
fn later_activity(
    rows: &[EventRow],
    selected: &[&EventRow],
    query: &RelationQuery,
    scope: &Scope,
    entities: &[Entity],
) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for event in selected {
        let Some(entity) = event.roles.get(&query.role) else {
            continue;
        };
        for next in rows.iter().filter(|row| {
            row.page > event.page
                && row.page <= scope.end_page
                && row.roles.values().any(|value| value == entity)
                // The same action recurring, or the entity as patient of
                // another event. A later unrelated act is not a qualification.
                && (row.event == event.event || row.roles.get("patient") == Some(entity))
        }) {
            if seen.insert((entity.clone(), next.page, next.event.clone())) {
                out.push(format!(
                    "later activity: {} — p{} ({})",
                    entity_display(entities, entity),
                    next.page,
                    next.event
                ));
            }
            if out.len() >= 5 {
                return out;
            }
        }
    }
    out
}

/// A state relation at `--as-of`: the latest state event per entity across all
/// state relations. A tie on the same page is ambiguous and is dropped.
fn selected_state<'a>(
    rows: &'a [EventRow],
    query: &RelationQuery,
    as_of: usize,
    states: &BTreeSet<String>,
) -> Vec<&'a EventRow> {
    let mut latest: BTreeMap<String, (&'a EventRow, bool)> = BTreeMap::new();
    for row in rows
        .iter()
        .filter(|row| row.page <= as_of && states.contains(&row.event))
    {
        let Some(entity) = row.roles.get(&query.role) else {
            continue;
        };
        match latest.get_mut(entity) {
            None => {
                latest.insert(entity.clone(), (row, false));
            }
            Some((current, ambiguous)) => {
                if row.page > current.page {
                    *current = row;
                    *ambiguous = false;
                } else if row.page == current.page && row.event != current.event {
                    *ambiguous = true;
                }
            }
        }
    }
    let mut out: Vec<&'a EventRow> = latest
        .into_values()
        .filter(|(row, ambiguous)| !*ambiguous && row.event == query.relation)
        .map(|(row, _)| row)
        .collect();
    out.sort_by(|left, right| {
        left.page
            .cmp(&right.page)
            .then_with(|| left.id.cmp(&right.id))
    });
    out
}

fn selected_query<'a>(
    event_rows: &'a [EventRow],
    later_rows: &'a [EventRow],
    query: &RelationQuery,
    scope: &Scope,
    as_of: Option<usize>,
    states: &BTreeSet<String>,
) -> Vec<&'a EventRow> {
    match as_of {
        Some(page) if states.contains(&query.relation) => {
            selected_state(later_rows, query, page, states)
        }
        _ => selected_events(event_rows, query, scope),
    }
}

/// The interval of the current state: its event page to the page before the
/// next state event of the same entity, or open.
fn state_interval(
    rows: &[EventRow],
    entity: &str,
    as_of: usize,
    states: &BTreeSet<String>,
    role: &str,
) -> Option<(usize, Option<usize>)> {
    let mut events: Vec<&EventRow> = rows
        .iter()
        .filter(|row| {
            states.contains(&row.event) && row.roles.get(role).map(String::as_str) == Some(entity)
        })
        .collect();
    events.sort_by_key(|row| row.page);
    let current = events.iter().rev().find(|row| row.page <= as_of)?;
    let next = events.iter().find(|row| row.page > current.page);
    Some((current.page, next.map(|row| row.page.saturating_sub(1))))
}

fn selected_events<'a>(
    rows: &'a [EventRow],
    query: &RelationQuery,
    scope: &Scope,
) -> Vec<&'a EventRow> {
    rows.iter()
        .filter(|row| {
            row.event == query.relation
                && row.page >= scope.start_page
                && row.page <= scope.end_page
        })
        .filter(|row| {
            query
                .filter
                .as_ref()
                .is_none_or(|(role, entity)| row.roles.get(role) == Some(entity))
        })
        .collect()
}

/// `--test proof` asserts provenance (which already runs); a path names a
/// golden answer. Expected objects are subsets: every asserted key must match,
/// and arrays match in full. That keeps a gate precise without pinning paths or
/// caveats that are not part of the answer.
fn answer_test(answer: &Answer<'_>) -> Result<(), String> {
    let Some(spec) = answer.options.test.as_deref() else {
        return Ok(());
    };
    if spec == "proof" || spec == "support" {
        return Ok(());
    }
    let path = Path::new(spec);
    if !path.is_file() {
        return Err(format!(
            "`{spec}` is neither `proof`, `support`, nor an existing JSON file"
        ));
    }
    let expected_text =
        fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let expected: serde_json::Value = serde_json::from_str(&expected_text)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let actual: serde_json::Value = serde_json::from_str(&answer_json(answer).render())
        .map_err(|error| format!("answer: {error}"))?;
    subset(&expected, &actual, "")
}

fn subset(
    expected: &serde_json::Value,
    actual: &serde_json::Value,
    path: &str,
) -> Result<(), String> {
    use serde_json::Value;
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            for (key, value) in expected {
                let Some(actual) = actual.get(key) else {
                    return Err(format!("{}: missing", join(path, key)));
                };
                subset(value, actual, &join(path, key))?;
            }
            Ok(())
        }
        (Value::Array(expected), Value::Array(actual)) => {
            if expected.len() != actual.len() {
                return Err(format!(
                    "{}: expected {} rows, got {}",
                    if path.is_empty() { "rows" } else { path },
                    expected.len(),
                    actual.len()
                ));
            }
            for (index, (expected, actual)) in expected.iter().zip(actual).enumerate() {
                subset(expected, actual, &format!("{path}[{index}]"))?;
            }
            Ok(())
        }
        (expected, actual) if expected == actual => Ok(()),
        (expected, actual) => Err(format!(
            "{}: expected {expected}, got {actual}",
            if path.is_empty() { "answer" } else { path }
        )),
    }
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_string()
    } else {
        format!("{path}.{key}")
    }
}

fn write_answer_cert(answer: &Answer<'_>, text: &str, path: &Path) -> Result<(), String> {
    let mut value: serde_json::Value = serde_json::from_str(&answer_json(answer).render())
        .map_err(|error| format!("answer certificate: {error}"))?;
    let (status, reason) = if !answer.proof.ok() {
        ("refused", Some("proof failed"))
    } else if let Some(reason) = answer.support_gate() {
        (
            if reason == "support failed" {
                "refused"
            } else {
                "unknown"
            },
            Some(reason),
        )
    } else {
        ("answer", None)
    };
    let profile_text = fs::read_to_string(answer.profile.dir.join("profile.tsv"))
        .map_err(|error| format!("{}: {error}", answer.profile.dir.display()))?;
    if let Some(object) = value.as_object_mut() {
        object.insert("version".to_string(), serde_json::json!(1));
        object.insert("status".to_string(), serde_json::json!(status));
        object.insert("reason".to_string(), serde_json::json!(reason));
        object.insert(
            "source_hash".to_string(),
            serde_json::json!(format!("{:016x}", fnv1a64(text.as_bytes()))),
        );
        object.insert(
            "profile_hash".to_string(),
            serde_json::json!(format!("{:016x}", fnv1a64(profile_text.as_bytes()))),
        );
        object.remove("hash");
    }
    let hash = certificate_hash(&value);
    if let Some(object) = value.as_object_mut() {
        object.insert(
            "hash".to_string(),
            serde_json::json!(format!("{hash:016x}")),
        );
    }
    let rendered =
        serde_json::to_string(&value).map_err(|error| format!("answer certificate: {error}"))?;
    fs::write(path, rendered).map_err(|error| format!("{}: {error}", path.display()))
}

fn write_discovery_cert(
    value: &serde_json::Value,
    source: &str,
    path: &Path,
) -> Result<(), String> {
    let source_text = fs::read_to_string(source).map_err(|error| format!("{source}: {error}"))?;
    let source_hash = format!("{:016x}", fnv1a64(source_text.as_bytes()));
    let mut cert = serde_json::json!({
        "version": 1,
        "kind": "discovery",
        "source": source,
        "source_hash": source_hash,
        "status": value.get("status").cloned().unwrap_or(serde_json::json!("unknown")),
        "question": value.get("question").cloned().unwrap_or(serde_json::json!("")),
        "rows": value.get("rows").cloned().unwrap_or(serde_json::json!([])),
        "retries": value.get("retries").cloned().unwrap_or(serde_json::json!([])),
        "absence": value.get("absence").cloned().unwrap_or(serde_json::json!([])),
        "support_profile": value.get("support_profile").cloned().unwrap_or(serde_json::json!("english")),
    });
    let hash = certificate_hash(&cert);
    cert["hash"] = serde_json::json!(format!("{hash:016x}"));
    fs::write(
        path,
        serde_json::to_string(&cert).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("{}: {error}", path.display()))
}

fn certificate_hash(value: &serde_json::Value) -> u64 {
    let mut copy = value.clone();
    if let Some(object) = copy.as_object_mut() {
        object.remove("hash");
    }
    let bytes = serde_json::to_string(&copy).unwrap_or_default();
    fnv1a64(bytes.as_bytes())
}

pub(crate) fn check_answer_command(args: &[String]) -> Result<ExitCode, String> {
    let mut cert = None;
    let mut source = None;
    let mut profile = None;
    let mut cache_dir = None;
    let mut json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--source" => {
                source = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--source` requires a document".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--profile" => {
                profile = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--profile` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--cache-dir" => {
                cache_dir = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--cache-dir` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown check-answer argument `{value}`"));
            }
            value => {
                if cert.is_some() {
                    return Err("`check-answer` takes one certificate".to_string());
                }
                cert = Some(value.to_string());
                index += 1;
            }
        }
    }
    let cert = cert.ok_or_else(|| "`check-answer` requires a certificate".to_string())?;
    let source = source.ok_or_else(|| "`check-answer` requires `--source`".to_string())?;
    let input = fs::read_to_string(&cert).map_err(|error| format!("{cert}: {error}"))?;
    let value: serde_json::Value =
        serde_json::from_str(&input).map_err(|error| format!("{cert}: {error}"))?;
    let expected_hash = value
        .get("hash")
        .and_then(|hash| hash.as_str())
        .ok_or_else(|| "certificate has no hash".to_string())?;
    let actual_hash = format!("{:016x}", certificate_hash(&value));
    if expected_hash != actual_hash {
        return Err(format!(
            "certificate hash mismatch: header {expected_hash}, body {actual_hash}"
        ));
    }
    let text = load_document(&source, cache_dir.as_deref(), false)?;
    let source_hash = value
        .get("source_hash")
        .and_then(|hash| hash.as_str())
        .ok_or_else(|| "certificate has no source hash".to_string())?;
    let actual_source = format!("{:016x}", fnv1a64(text.as_bytes()));
    if source_hash != actual_source {
        return Err(format!(
            "source hash mismatch: certificate {source_hash}, source {actual_source}"
        ));
    }
    if value.get("kind").and_then(|kind| kind.as_str()) == Some("discovery") {
        let pages = parse_pages(&text);
        let rows = value
            .get("rows")
            .and_then(|rows| rows.as_array())
            .ok_or_else(|| "certificate has no rows".to_string())?;
        for (index, row) in rows.iter().enumerate() {
            let page = row
                .get("page")
                .and_then(|page| page.as_u64())
                .ok_or_else(|| format!("row {index}: page"))? as usize;
            let quote = row
                .get("quote")
                .and_then(|quote| quote.as_str())
                .ok_or_else(|| format!("row {index}: quote"))?;
            if let Some(reason) = quote_reason(&pages, page, quote) {
                return Err(format!("row {index}: {reason}: {quote}"));
            }
            let status = row
                .get("support")
                .and_then(|support| support.get("status"))
                .and_then(|status| status.as_str())
                .ok_or_else(|| format!("row {index}: support status"))?;
            if !matches!(status, "supported" | "provenance" | "unknown") {
                return Err(format!("row {index}: unknown support status `{status}`"));
            }
        }
        if json {
            println!(
                "{}",
                Json::object(vec![
                    ("status", Json::string("ok")),
                    ("kind", Json::string("discovery")),
                    ("rows", Json::number(rows.len())),
                    ("source_hash", Json::string(source_hash)),
                ])
                .render()
            );
        } else {
            println!("certificate: ok ({} rows, discovery)", rows.len());
        }
        return Ok(ExitCode::SUCCESS);
    }
    let profile = profile.ok_or_else(|| "`check-answer` requires `--profile`".to_string())?;
    let profile_dir = Path::new(&profile);
    let profile = load_profile_dir(profile_dir)?;
    let profile_text = fs::read_to_string(profile_dir.join("profile.tsv"))
        .map_err(|error| format!("{}: {error}", profile_dir.display()))?;
    let profile_hash = value
        .get("profile_hash")
        .and_then(|hash| hash.as_str())
        .ok_or_else(|| "certificate has no profile hash".to_string())?;
    let actual_profile = format!("{:016x}", fnv1a64(profile_text.as_bytes()));
    if profile_hash != actual_profile {
        return Err(format!(
            "profile hash mismatch: certificate {profile_hash}, profile {actual_profile}"
        ));
    }
    let entities = load_entities(&profile.entities)?;
    let entity_map: BTreeMap<String, &Entity> = entities
        .iter()
        .map(|entity| (entity.id.clone(), entity))
        .collect();
    let pages = parse_pages(&text);
    let attestations = match &profile.events {
        Some(path) => load_events(path, profile.roles.as_ref(), &entity_map)?,
        None => Vec::new(),
    };
    let rows = value
        .get("rows")
        .and_then(|rows| rows.as_array())
        .ok_or_else(|| "certificate has no rows".to_string())?;
    let mut checked = 0usize;
    let mut worst = SupportStatus::Supported;
    for (index, row) in rows.iter().enumerate() {
        let page = row
            .get("page")
            .and_then(|page| page.as_u64())
            .ok_or_else(|| format!("row {index}: page"))? as usize;
        let quote = row
            .get("quote")
            .and_then(|quote| quote.as_str())
            .ok_or_else(|| format!("row {index}: quote"))?;
        if let Some(reason) = quote_reason(&pages, page, quote) {
            return Err(format!("row {index}: {reason}: {quote}"));
        }
        let id = row
            .get("id")
            .and_then(|id| id.as_str())
            .ok_or_else(|| format!("row {index}: id"))?;
        let claimed = row
            .get("support")
            .and_then(|support| support.get("status"))
            .and_then(|status| status.as_str())
            .ok_or_else(|| format!("row {index}: support status"))?;
        let claimed_status = parse_support_status(claimed)
            .ok_or_else(|| format!("row {index}: unknown support `{claimed}`"))?;
        let actual = if let Some(entity_id) = id.strip_prefix("entity:") {
            let entity = entity_map
                .get(entity_id)
                .ok_or_else(|| format!("row {index}: unknown entity `{entity_id}`"))?;
            if let Some((expected_page, expected_quote)) = first_mention(&pages, entity)
                && (expected_page != page || normalize(&expected_quote) != normalize(quote))
            {
                return Err(format!(
                    "row {index}: quote is not the first mention of `{entity_id}`"
                ));
            }
            support_entity(
                &EntityRow {
                    id: entity_id.to_string(),
                    display: entity.display.clone(),
                    mentions: 0,
                    page,
                    quote: quote.to_string(),
                },
                &entity_map,
            )
        } else {
            let attestation = attestations
                .iter()
                .find(|attestation| attestation.id == id)
                .ok_or_else(|| format!("row {index}: unknown event `{id}`"))?;
            let expected = pages
                .iter()
                .find(|page| page.number == attestation.page)
                .and_then(|page| find_sentence(&page.text, &attestation.quote))
                .ok_or_else(|| format!("row {index}: attested quote not on its page"))?;
            if attestation.page != page || normalize(&expected) != normalize(quote) {
                return Err(format!(
                    "row {index}: quote is not the attested sentence for `{id}`"
                ));
            }
            let relation = profile
                .relations
                .iter()
                .find(|relation| relation.id == attestation.event)
                .ok_or_else(|| {
                    format!("row {index}: undeclared relation `{}`", attestation.event)
                })?;
            let sentence = pages
                .iter()
                .find(|page| page.number == attestation.page)
                .and_then(|page| find_sentence(&page.text, quote))
                .unwrap_or_else(|| quote.to_string());
            support_event(
                &pages,
                &EventRow {
                    id: attestation.id.clone(),
                    event: attestation.event.clone(),
                    page: attestation.page,
                    quote: quote.to_string(),
                    sentence,
                    scene: String::new(),
                    order: 0,
                    roles: attestation.roles.clone(),
                },
                relation,
                &profile,
                &entity_map,
            )
        };
        if claimed_status != actual.status {
            return Err(format!(
                "row {index}: support is `{claimed}`, source says `{}`",
                actual.status.label()
            ));
        }
        worst = worst.max(actual.status);
        checked += 1;
    }
    let claimed_support = value
        .get("support")
        .and_then(|support| support.get("status"))
        .and_then(|status| status.as_str())
        .ok_or_else(|| "certificate has no support summary".to_string())?;
    if claimed_support != worst.label() {
        return Err(format!(
            "support summary is `{claimed_support}`, rows say `{}`",
            worst.label()
        ));
    }
    let claimed_status = value.get("status").and_then(|status| status.as_str());
    if claimed_status == Some("answer") && worst == SupportStatus::Unsupported {
        return Err("certificate status is `answer` with an unsupported row".to_string());
    }
    let start = value
        .get("scope")
        .and_then(|scope| scope.get("start"))
        .and_then(|start| start.as_u64())
        .unwrap_or(1) as usize;
    let end = value
        .get("scope")
        .and_then(|scope| scope.get("end"))
        .and_then(|end| end.as_u64())
        .unwrap_or(usize::MAX as u64) as usize;
    if let Some(absence) = value.get("absence").and_then(|absence| absence.as_array()) {
        for (index, entry) in absence.iter().enumerate() {
            let relation = entry
                .get("relation")
                .and_then(|relation| relation.as_str())
                .ok_or_else(|| format!("absence {index}: relation"))?;
            let declared = profile
                .relations
                .iter()
                .find(|declared| declared.id == relation)
                .ok_or_else(|| format!("absence {index}: undeclared relation `{relation}`"))?;
            let status = entry
                .get("status")
                .and_then(|status| status.as_str())
                .unwrap_or_default();
            if status != "checked" {
                return Err(format!("absence {index}: status `{status}` is not checked"));
            }
            let rows = entry
                .get("rows")
                .and_then(|rows| rows.as_u64())
                .ok_or_else(|| format!("absence {index}: rows"))? as usize;
            let actual = attestations
                .iter()
                .filter(|attestation| {
                    attestation.event == declared.id
                        && attestation.page >= start
                        && attestation.page <= end
                })
                .count();
            if rows != actual {
                return Err(format!(
                    "absence {index}: certificate says {rows} rows, source has {actual}"
                ));
            }
            if let Some(rejected) = entry.get("rejected").and_then(|rows| rows.as_array()) {
                for (at, row) in rejected.iter().enumerate() {
                    let page = row
                        .get("page")
                        .and_then(|page| page.as_u64())
                        .ok_or_else(|| format!("absence {index} rejected {at}: page"))?
                        as usize;
                    let sentence = row
                        .get("sentence")
                        .and_then(|sentence| sentence.as_str())
                        .ok_or_else(|| format!("absence {index} rejected {at}: sentence"))?;
                    if let Some(reason) = quote_reason(&pages, page, sentence) {
                        return Err(format!(
                            "absence {index} rejected {at}: {reason}: {sentence}"
                        ));
                    }
                    if row
                        .get("reason")
                        .and_then(|reason| reason.as_str())
                        .is_none_or(str::is_empty)
                    {
                        return Err(format!("absence {index} rejected {at}: empty reason"));
                    }
                }
            }
        }
    }
    if json {
        println!(
            "{}",
            Json::object(vec![
                ("status", Json::string("ok")),
                ("rows", Json::number(checked)),
                ("source_hash", Json::string(source_hash)),
                ("profile_hash", Json::string(profile_hash)),
            ])
            .render()
        );
    } else {
        println!("certificate: ok ({checked} rows)");
    }
    Ok(ExitCode::SUCCESS)
}

fn parse_support_status(label: &str) -> Option<SupportStatus> {
    match label {
        "supported" => Some(SupportStatus::Supported),
        "unknown" => Some(SupportStatus::Unknown),
        "unsupported" => Some(SupportStatus::Unsupported),
        _ => None,
    }
}

fn print_why(answer: &Answer<'_>) {
    if !answer.options.why {
        return;
    }
    let outcome = if !answer.proof.ok() {
        "refused"
    } else if let Some(reason) = answer.support_gate() {
        if reason == "support failed" {
            "refused"
        } else {
            "unknown"
        }
    } else {
        "answered"
    };
    eprintln!(
        "why: outcome={outcome}; support={}; scope=p{}–p{}; rows=entities:{} events:{}; queries:{}",
        answer.support_summary.status.label(),
        answer.scope.start_page,
        answer.scope.end_page,
        answer.entity_rows.len(),
        answer.event_rows.len(),
        answer.queries.len()
    );
}

fn print_text(answer: &Answer<'_>) {
    print_why(answer);
    if !answer.proof.ok() {
        answer.proof.print();
        return;
    }
    if let Some(reason) = answer.support_gate() {
        answer.support_summary.print();
        if reason == "support failed" {
            println!("refused: {reason}");
        } else {
            println!("unknown: {reason}");
        }
        return;
    }
    let options = answer.options;
    let queries = answer.queries;
    let profile = answer.profile;
    let entities = answer.entities;
    let entity_rows = answer.entity_rows;
    let event_rows = answer.event_rows;
    let later_rows = answer.later_rows;
    let candidates = answer.candidates;
    let scope = answer.scope;
    let context = answer.context;
    let state_set: BTreeSet<String> = profile
        .relations
        .iter()
        .filter(|relation| relation.state)
        .map(|relation| relation.id.clone())
        .collect();
    let as_of = options.as_of;
    let has_entities = queries.iter().any(|query| matches!(query, Query::Entities));
    let relation_queries: Vec<&RelationQuery> = queries
        .iter()
        .filter_map(|query| match query {
            Query::Relation(query) => Some(query),
            Query::Entities => None,
        })
        .collect();
    let counted = options.question().to_lowercase().contains("how many")
        && relation_queries.len() == 1
        && !has_entities;
    let threshold = threshold_cue(options.question());
    let first = asks_first(options.question());
    let scope_label = if scope.start_page > 1 {
        format!("p{}–p{}", scope.start_page, scope.end_page)
    } else {
        match &scope.end_scope {
            Some(scope_id) => format!("through p{} (scope {scope_id})", scope.end_page),
            None => format!("through p{}", scope.end_page),
        }
    };
    let plan = queries
        .iter()
        .map(|query| match query {
            Query::Entities => profile.entity_label.clone(),
            Query::Relation(query) => relation_label(profile, &query.relation).to_string(),
        })
        .collect::<Vec<_>>()
        .join(" + ");
    println!("question: {}", options.question());
    println!(
        "plan: {plan} (document: {}; scope: {scope_label})",
        options.document
    );
    println!();
    if has_entities {
        let shown = entity_rows
            .iter()
            .take(3)
            .map(|row| row.display.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let more = entity_rows.len().saturating_sub(3);
        let suffix = if more > 0 {
            format!(" (+{more} more)")
        } else {
            String::new()
        };
        println!(
            "answer: {} {}{suffix}",
            entity_rows.len(),
            profile.entity_label
        );
        if !shown.is_empty() {
            println!("  {shown}");
        }
    }
    for query in &relation_queries {
        let (selected, _) = narrow_first(
            selected_query(event_rows, later_rows, query, scope, as_of, &state_set),
            first,
        );
        let label = relation_label(profile, &query.relation).to_lowercase();
        if selected.is_empty() {
            println!("answer: no attestation for {label}");
        } else if counted || selected.len() > 1 {
            println!("answer: {} {label}", selected.len());
            let shown = selected
                .iter()
                .take(6)
                .map(|row| {
                    let entity = row
                        .roles
                        .get(&query.role)
                        .map(|id| entity_display(entities, id))
                        .unwrap_or_default();
                    format!("{entity} (p{})", row.page)
                })
                .collect::<Vec<_>>()
                .join(", ");
            let more = selected.len().saturating_sub(6);
            let suffix = if more > 0 {
                format!(" (+{more} more)")
            } else {
                String::new()
            };
            println!("  {shown}{suffix}");
        } else if let Some(row) = selected.first() {
            let entity = row
                .roles
                .get(&query.role)
                .map(|id| entity_display(entities, id))
                .unwrap_or_default();
            println!("answer: {entity} — p{}", row.page);
            println!("  {}: \"{}\"", query.relation, row.quote);
            if let Some(block) = context.get(&row.id)
                && let Some((origin, line)) = &block.origin
            {
                println!("  origin: {origin} — p{} — \"{line}\"", row.page);
            }
        }
    }
    if options.explain {
        println!("profile: {}", profile.title);
        if let Some(path) = &profile.cue_lexicon {
            println!("cue lexicon: {}", path.display());
        }
        println!(
            "method: {} proxy + candidate gate + source attestations",
            profile.salience
        );
        println!(
            "gate: admitted {}; refused {}; out of scope {}",
            scope.admitted, scope.refused, scope.out_of_scope
        );
    }

    if has_entities {
        println!("\n{} ({} proxy):", profile.entity_label, profile.salience);
        for (index, row) in entity_rows.iter().enumerate() {
            println!(
                "  {}. {} — {} mentions{}",
                index + 1,
                row.display,
                row.mentions,
                support_note(answer.support_of(&format!("entity:{}", row.id)))
            );
        }
    }

    for query in &relation_queries {
        let label = relation_label(profile, &query.relation);
        let (selected, first_page) = narrow_first(
            selected_query(event_rows, later_rows, query, scope, as_of, &state_set),
            first,
        );
        if let Some(page) = first_page {
            println!("first: p{page}");
        }
        if counted {
            println!("count: {}", selected.len());
        }
        if let Some((compare, limit)) = threshold {
            let attested = selected.len() as u128;
            println!("attested: {attested}");
            println!("compare: {attested} {} {limit}", compare.symbol());
            println!(
                "verdict: {}",
                if compare.holds(attested, limit) {
                    "yes"
                } else {
                    "no"
                }
            );
        }
        let filter = query
            .filter
            .as_ref()
            .map(|(role, entity)| format!("; {role}={}", entity_display(entities, entity)));
        println!(
            "\n{label} (source-attested; role: {}{}):",
            query.role,
            filter.unwrap_or_default()
        );
        if selected.is_empty() {
            println!("  (no attestations)");
            if options.explain {
                let rows = event_rows
                    .iter()
                    .filter(|row| row.event == query.relation)
                    .count();
                let rejected = candidates
                    .iter()
                    .filter(|row| row.candidate.event == query.relation)
                    .count();
                println!("  absence: checked {rows} admitted rows; rejected {rejected} candidates");
            }
        }
        for row in &selected {
            let Some(entity) = row.roles.get(&query.role) else {
                continue;
            };
            let scene = if row.scene.is_empty() {
                String::new()
            } else {
                format!(" — scope {} (order {})", row.scene, row.order)
            };
            let roles = if row.roles.len() > 1 {
                let roles = row
                    .roles
                    .iter()
                    .map(|(role, entity)| format!("{role}={}", entity_display(entities, entity)))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(" [{roles}]")
            } else {
                String::new()
            };
            println!(
                "  - {} — p{}{} — \"{}\"{}{}",
                entity_display(entities, entity),
                row.page,
                scene,
                row.quote,
                roles,
                support_note(answer.support_of(&format!("event:{}", row.id)))
            );
            if let Some(block) = context.get(&row.id) {
                if !block.lines.is_empty() {
                    println!("    context (preceding, not an assertion):");
                    for line in &block.lines {
                        println!("      - p{} — \"{}\"", row.page, line);
                    }
                }
                if let Some((entity, line)) = &block.origin {
                    println!("    origin (subject in context, not an assertion):");
                    println!("      - {entity} — p{} — \"{}\"", row.page, line);
                }
            }
            if let Some(page) = as_of
                && state_set.contains(&query.relation)
                && let Some((start, end)) =
                    state_interval(later_rows, entity, page, &state_set, &query.role)
            {
                let end = end.map_or("open".to_string(), |page| format!("p{page}"));
                println!("    state: {} p{start}–{end}", row.event);
            }
        }
        if !(as_of.is_some() && state_set.contains(&query.relation)) {
            for later in later_activity(later_rows, &selected, query, scope, entities) {
                println!("    {later}");
            }
        }
    }

    if queries.len() > 1 {
        let mut sets: Vec<BTreeSet<String>> = Vec::new();
        if has_entities {
            sets.push(entity_rows.iter().map(|row| row.id.clone()).collect());
        }
        for query in &relation_queries {
            sets.push(
                selected_query(event_rows, later_rows, query, scope, as_of, &state_set)
                    .into_iter()
                    .filter_map(|row| row.roles.get(&query.role).cloned())
                    .collect(),
            );
        }
        if let Some(first) = sets.first() {
            let mut intersection = first.clone();
            for set in sets.iter().skip(1) {
                intersection = intersection.intersection(set).cloned().collect();
            }
            let names = intersection
                .iter()
                .map(|id| entity_display(entities, id))
                .collect::<Vec<_>>()
                .join(", ");
            if names.is_empty() {
                println!("\n{}: no common rows", profile.intersection_label);
            } else {
                println!("\n{}: {names}", profile.intersection_label);
            }
        }
    }

    if options.explain && !answer.retries.is_empty() {
        println!("\nretries: {}", answer.retries.len());
        for retry in answer.retries.iter().take(5) {
            println!(
                "  - {} -> {} ({}){}",
                retry.from,
                retry.to,
                retry.slot,
                if retry.reason.is_empty() {
                    String::new()
                } else {
                    format!(": {}", retry.reason)
                }
            );
        }
    }

    if options.explain && !candidates.is_empty() {
        println!("\nrefused candidates: {}", candidates.len());
        for candidate in candidates.iter().take(5) {
            println!(
                "  - {} — p{} — {} — {} — \"{}\"",
                candidate.candidate.display,
                candidate.candidate.page,
                candidate.candidate.source.label(),
                candidate.reason,
                truncate(&candidate.candidate.sentence, 140)
            );
        }
    }

    println!("\ncaveats:");
    if has_entities {
        println!(
            "  - `{}` uses a `{}` proxy; the text does not define importance.",
            profile.entity_label, profile.salience
        );
    }
    for query in &relation_queries {
        println!(
            "  - `{}` coverage is the admitted subset; absence is not evidence of absence.",
            relation_label(profile, &query.relation)
        );
    }
    // The caveat is the declared temporal profile of the answered kinds, not
    // one sentence repeated for every question.
    let mut caveats = BTreeSet::new();
    for query in &relation_queries {
        caveats.insert(rheo_reason::schema::temporal(&query.relation).caveat());
    }
    for caveat in caveats {
        println!("  - {caveat}");
    }
    println!(
        "  - the set is what the declared cue admits; a case not labelled this way is outside."
    );
    println!("  - scope is {scope_label}; later pages are out of scope.");
    if let Some(status) = answer.validation {
        println!("\nvalidation: {status}");
    }
    if options.explain || options.test.as_deref() == Some("proof") {
        answer.proof.print();
    }
    if options.explain
        || options.test.as_deref() == Some("support")
        || answer.support_summary.status != SupportStatus::Supported
    {
        answer.support_summary.print();
    }
}

fn support_note(support: Option<&RowSupport>) -> String {
    let Some(support) = support else {
        return " [support: unchecked]".to_string();
    };
    if support.status == SupportStatus::Supported {
        return String::new();
    }
    let detail = support
        .failures
        .first()
        .map(|failure| failure.detail.as_str())
        .unwrap_or("no detail");
    format!(" [support: {} — {detail}]", support.status.label())
}

/// A refusal is a field, not a sentence: an agent must not parse text to learn
/// that there is no answer.
fn unknown(options: &Options, message: &str) -> u8 {
    if options.json {
        println!(
            "{}",
            Json::object(vec![
                ("question", Json::string(options.question())),
                ("status", Json::string("unknown")),
                ("reason", Json::string(message)),
                ("hint", Json::Null),
                ("count", Json::Null),
                ("scope", Json::Null),
                ("rows", Json::Array(Vec::new())),
            ])
            .render()
        );
    } else {
        println!("unknown: {message}");
    }
    1
}

fn refuse(options: &Options, message: &str) -> u8 {
    if options.json {
        println!(
            "{}",
            Json::object(vec![
                ("question", Json::string(options.question())),
                ("status", Json::string("refused")),
                ("reason", Json::string(message)),
                ("hint", Json::Null),
                ("count", Json::Null),
                ("scope", Json::Null),
                ("rows", Json::Array(Vec::new())),
            ])
            .render()
        );
    } else {
        println!("refused: {message}");
    }
    1
}

fn print_json(answer: &Answer<'_>) {
    print_why(answer);
    if !answer.proof.ok() {
        println!(
            "{}",
            Json::object(vec![
                ("document", Json::string(&answer.options.document)),
                ("question", Json::string(answer.options.question())),
                ("status", Json::string("refused")),
                ("outcome", Json::string("refused")),
                ("reason_code", Json::string("unsupported_request")),
                ("reason", Json::string("proof failed")),
                ("hint", Json::Null),
                ("count", Json::Null),
                ("scope", Json::Null),
                ("rows", Json::Array(Vec::new())),
                ("proof", answer.proof.json()),
            ])
            .render()
        );
        return;
    }
    if let Some(reason) = answer.support_gate() {
        let status = if reason == "support failed" {
            "refused"
        } else {
            "unknown"
        };
        println!(
            "{}",
            Json::object(vec![
                ("document", Json::string(&answer.options.document)),
                ("question", Json::string(answer.options.question())),
                ("status", Json::string(status)),
                ("outcome", Json::string(status)),
                (
                    "reason_code",
                    Json::string(if status == "refused" {
                        "unsupported_request"
                    } else {
                        "no_attested_answer"
                    })
                ),
                ("reason", Json::string(reason)),
                ("hint", Json::Null),
                ("count", Json::Null),
                ("scope", Json::Null),
                ("rows", Json::Array(Vec::new())),
                ("proof", answer.proof.json()),
                ("support", answer.support_summary.json()),
            ])
            .render()
        );
        return;
    }
    println!("{}", answer_json(answer).render());
}

fn answer_json(answer: &Answer<'_>) -> Json {
    let options = answer.options;
    let queries = answer.queries;
    let profile = answer.profile;
    let entities = answer.entities;
    let entity_rows = answer.entity_rows;
    let event_rows = answer.event_rows;
    let later_rows = answer.later_rows;
    let candidates = answer.candidates;
    let scope = answer.scope;
    let state_set: BTreeSet<String> = profile
        .relations
        .iter()
        .filter(|relation| relation.state)
        .map(|relation| relation.id.clone())
        .collect();
    let as_of = options.as_of;
    let threshold = threshold_cue(options.question());
    let first = asks_first(options.question());
    let entities_json = entity_rows
        .iter()
        .map(|row| {
            Json::object(vec![
                ("entity", Json::string(&row.display)),
                ("mentions", Json::number(row.mentions)),
                ("page", Json::number(row.page)),
                ("quote", Json::string(&row.quote)),
                (
                    "support",
                    answer.support_json(&format!("entity:{}", row.id)),
                ),
            ])
        })
        .collect();
    let relations: Vec<Json> = queries
        .iter()
        .filter_map(|query| match query {
            Query::Entities => None,
            Query::Relation(query) => Some(query),
        })
        .map(|query| {
            let selected = selected_query(event_rows, later_rows, query, scope, as_of, &state_set);
            let events = selected
                .iter()
                .map(|row| {
                    let entity = row.roles.get(&query.role).cloned().unwrap_or_default();
                    let roles = row
                        .roles
                        .iter()
                        .map(|(role, entity)| {
                            (
                                role.as_str(),
                                Json::string(entity_display(entities, entity)),
                            )
                        })
                        .collect();
                    Json::object(vec![
                        ("entity", Json::string(entity_display(entities, &entity))),
                        ("page", Json::number(row.page)),
                        ("scope", Json::string(&row.scene)),
                        ("order", Json::number(row.order)),
                        ("quote", Json::string(&row.quote)),
                        ("sentence", Json::string(&row.sentence)),
                        ("status", Json::string("admitted")),
                        ("support", answer.support_json(&format!("event:{}", row.id))),
                        ("roles", Json::object(roles)),
                        (
                            "context",
                            Json::array(
                                answer
                                    .context
                                    .get(&row.id)
                                    .map(|block| {
                                        block
                                            .lines
                                            .iter()
                                            .map(|line| {
                                                Json::object(vec![
                                                    ("page", Json::number(row.page)),
                                                    ("quote", Json::string(line)),
                                                    ("kind", Json::string("preceding")),
                                                ])
                                            })
                                            .collect()
                                    })
                                    .unwrap_or_default(),
                            ),
                        ),
                        (
                            "origin",
                            match answer
                                .context
                                .get(&row.id)
                                .and_then(|block| block.origin.as_ref())
                            {
                                Some((entity, line)) => Json::object(vec![
                                    ("entity", Json::string(entity)),
                                    ("page", Json::number(row.page)),
                                    ("quote", Json::string(line)),
                                    ("kind", Json::string("subject_in_context")),
                                ]),
                                None => Json::Null,
                            },
                        ),
                    ])
                })
                .collect();
            Json::object(vec![
                ("relation", Json::string(&query.relation)),
                (
                    "label",
                    Json::string(relation_label(profile, &query.relation)),
                ),
                ("role", Json::string(&query.role)),
                (
                    "filter",
                    query.filter.as_ref().map_or(Json::Null, |(role, entity)| {
                        Json::object(vec![
                            ("role", Json::string(role)),
                            ("entity", Json::string(entity_display(entities, entity))),
                        ])
                    }),
                ),
                ("events", Json::Array(events)),
            ])
        })
        .collect();
    let mut sets: Vec<BTreeSet<String>> = Vec::new();
    if queries.iter().any(|query| matches!(query, Query::Entities)) {
        sets.push(entity_rows.iter().map(|row| row.id.clone()).collect());
    }
    for query in queries {
        if let Query::Relation(query) = query {
            sets.push(
                selected_query(event_rows, later_rows, query, scope, as_of, &state_set)
                    .into_iter()
                    .filter_map(|row| row.roles.get(&query.role).cloned())
                    .collect(),
            );
        }
    }
    let intersection = if sets.len() > 1 {
        let mut intersection = sets[0].clone();
        for set in sets.iter().skip(1) {
            intersection = intersection.intersection(set).cloned().collect();
        }
        intersection
            .iter()
            .map(|id| Json::string(entity_display(entities, id)))
            .collect()
    } else {
        Vec::new()
    };
    let candidates_json = candidates
        .iter()
        .map(|row| {
            Json::object(vec![
                ("entity", Json::string(&row.candidate.display)),
                ("event", Json::string(&row.candidate.event)),
                ("page", Json::number(row.candidate.page)),
                ("sentence", Json::string(&row.candidate.sentence)),
                ("source", Json::string(row.candidate.source.label())),
                ("reason", Json::string(&row.reason)),
                ("status", Json::string("refused")),
            ])
        })
        .collect();
    let absence: Vec<Json> = queries
        .iter()
        .filter_map(|query| match query {
            Query::Entities => None,
            Query::Relation(query) => {
                let selected = narrow_first(
                    selected_query(event_rows, later_rows, query, scope, as_of, &state_set),
                    first,
                )
                .0;
                if !selected.is_empty() {
                    return None;
                }
                let rows = event_rows
                    .iter()
                    .filter(|row| row.event == query.relation)
                    .count();
                let rejected: Vec<Json> = candidates
                    .iter()
                    .filter(|row| row.candidate.event == query.relation)
                    .take(10)
                    .map(|row| {
                        Json::object(vec![
                            ("page", Json::number(row.candidate.page)),
                            ("source", Json::string(row.candidate.source.label())),
                            ("reason", Json::string(&row.reason)),
                            ("sentence", Json::string(&row.candidate.sentence)),
                        ])
                    })
                    .collect();
                Some(Json::object(vec![
                    ("relation", Json::string(&query.relation)),
                    ("status", Json::string("checked")),
                    ("rows", Json::number(rows)),
                    ("rejected", Json::Array(rejected)),
                ]))
            }
        })
        .collect();
    let plan = queries
        .iter()
        .map(|query| match query {
            Query::Entities => Json::string(&profile.entity_label),
            Query::Relation(query) => Json::string(relation_label(profile, &query.relation)),
        })
        .collect();
    let mut seen = BTreeSet::new();
    let rows: Vec<Json> = queries
        .iter()
        .flat_map(|query| match query {
            Query::Relation(query) => narrow_first(
                selected_query(event_rows, later_rows, query, scope, as_of, &state_set),
                first,
            )
            .0
            .into_iter()
            .map(|row| (row.page, row.sentence.clone(), row.id.clone()))
            .collect::<Vec<_>>(),
            Query::Entities => entity_rows
                .iter()
                .map(|row| (row.page, row.quote.clone(), format!("entity:{}", row.id)))
                .collect(),
        })
        .filter(|(_, _, id)| seen.insert(id.clone()))
        .map(|(page, quote, id)| {
            let support_key = if id.starts_with("entity:") {
                id.clone()
            } else {
                format!("event:{id}")
            };
            Json::object(vec![
                ("page", Json::number(page)),
                ("quote", Json::string(quote)),
                ("id", Json::string(&id)),
                ("proof", Json::string(&id)),
                ("support", answer.support_json(&support_key)),
            ])
        })
        .collect();
    Json::object(vec![
        ("document", Json::string(&options.document)),
        ("question", Json::string(options.question())),
        ("as_of", options.as_of.map_or(Json::Null, Json::number)),
        ("status", Json::string("answer")),
        ("outcome", Json::string(answer.outcome())),
        ("reason_code", Json::string(answer.reason_code())),
        ("reason", Json::Null),
        ("hint", Json::Null),
        (
            "count",
            if (options.question().to_lowercase().contains("how many") || threshold.is_some())
                && queries.len() == 1
                && let Query::Relation(query) = &queries[0]
            {
                Json::number(
                    narrow_first(
                        selected_query(event_rows, later_rows, query, scope, as_of, &state_set),
                        first,
                    )
                    .0
                    .len(),
                )
            } else {
                Json::Null
            },
        ),
        ("value", Json::Null),
        (
            "threshold",
            threshold.map_or(Json::Null, |(compare, limit)| {
                let attested = match queries {
                    [Query::Relation(query)] => narrow_first(
                        selected_query(event_rows, later_rows, query, scope, as_of, &state_set),
                        first,
                    )
                    .0
                    .len() as u128,
                    _ => 0,
                };
                Json::object(vec![
                    ("compare", Json::string(compare.symbol())),
                    ("limit", Json::number(limit)),
                    ("holds", Json::bool(compare.holds(attested, limit))),
                ])
            }),
        ),
        ("comparison", Json::Null),
        (
            "notes",
            Json::Array(
                queries
                    .iter()
                    .filter_map(|query| match query {
                        Query::Relation(query) => Some(query),
                        Query::Entities => None,
                    })
                    .flat_map(|query| {
                        if let Some(page) = as_of
                            && state_set.contains(&query.relation)
                        {
                            let selected = selected_query(
                                event_rows, later_rows, query, scope, as_of, &state_set,
                            );
                            return selected
                                .iter()
                                .filter_map(|row| {
                                    let entity = row.roles.get(&query.role)?;
                                    let (start, end) = state_interval(
                                        later_rows,
                                        entity,
                                        page,
                                        &state_set,
                                        &query.role,
                                    )?;
                                    let end =
                                        end.map_or("open".to_string(), |page| format!("p{page}"));
                                    Some(Json::string(format!(
                                        "state: {} p{start}–{end}",
                                        row.event
                                    )))
                                })
                                .collect::<Vec<_>>();
                        }
                        let selected =
                            selected_query(event_rows, later_rows, query, scope, as_of, &state_set);
                        later_activity(later_rows, &selected, query, scope, entities)
                            .into_iter()
                            .map(Json::string)
                            .collect::<Vec<_>>()
                    })
                    .collect(),
            ),
        ),
        ("rows", Json::Array(rows)),
        ("profile", Json::string(&profile.title)),
        ("entity_label", Json::string(&profile.entity_label)),
        (
            "intersection_label",
            Json::string(&profile.intersection_label),
        ),
        ("salience", Json::string(&profile.salience)),
        ("plan", Json::Array(plan)),
        ("entities", Json::Array(entities_json)),
        ("relations", Json::Array(relations)),
        ("intersection", Json::Array(intersection)),
        ("candidates", Json::Array(candidates_json)),
        (
            "retries",
            Json::Array(
                answer
                    .retries
                    .iter()
                    .map(|retry| {
                        Json::object(vec![
                            ("from", Json::string(&retry.from)),
                            ("to", Json::string(&retry.to)),
                            ("slot", Json::string(&retry.slot)),
                            ("reason", Json::string(&retry.reason)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("absence", Json::Array(absence)),
        (
            "scope",
            Json::object(vec![
                ("start", Json::number(scope.start_page)),
                ("end", Json::number(scope.end_page)),
                (
                    "label",
                    Json::string(if scope.start_page > 1 {
                        format!("p{}–p{}", scope.start_page, scope.end_page)
                    } else {
                        format!("through p{}", scope.end_page)
                    }),
                ),
                ("end_page", Json::number(scope.end_page)),
                (
                    "end_scope",
                    scope.end_scope.as_ref().map_or(Json::Null, Json::string),
                ),
            ]),
        ),
        (
            "gate",
            Json::object(vec![
                ("admitted", Json::number(scope.admitted)),
                ("refused", Json::number(scope.refused)),
                ("out_of_scope", Json::number(scope.out_of_scope)),
            ]),
        ),
        (
            "validation",
            answer.validation.map_or(Json::Null, Json::string),
        ),
        ("caveats", {
            let mut caveats = vec![
                Json::string(format!(
                    "`{}` uses a `{}` proxy; the text does not define importance.",
                    profile.entity_label, profile.salience
                )),
                Json::string(
                    "relation coverage is the admitted subset; absence is not evidence of absence.",
                ),
            ];
            let mut temporal = BTreeSet::new();
            for query in queries {
                if let Query::Relation(query) = query {
                    temporal.insert(rheo_reason::schema::temporal(&query.relation).caveat());
                }
            }
            caveats.extend(temporal.into_iter().map(Json::string));
            caveats.push(Json::string(
                "the set is what the declared cue admits; a case not labelled this way is outside.",
            ));
            caveats.push(Json::string("pages after the scope are out of scope."));
            Json::Array(caveats)
        }),
        ("proof", answer.proof.json()),
        ("support", answer.support_summary.json()),
    ])
}

fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let mut out: String = text.chars().take(limit).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real temporary document, so parsing never falls back to the global
    /// library (whose contents depend on the developer's machine).
    fn temp_document(label: &str) -> String {
        let path =
            std::env::temp_dir().join(format!("rheo-ask-{label}-{}.txt", std::process::id()));
        fs::write(&path, "text").expect("temp document");
        path.display().to_string()
    }

    #[test]
    fn repair_intent_is_imperative() {
        assert!(crate::route::is_repair("Fix the failing request"));
        assert!(crate::route::is_repair("Please repair the broken import"));
        assert!(crate::route::is_repair("The build is broken"));
        assert!(!crate::route::is_repair(
            "How do I fix the failing request?"
        ));
        assert!(!crate::route::is_repair("Why does it fail"));
        assert!(!crate::route::is_repair("What is broken?"));
        assert!(!crate::route::is_repair("Can you fix this?"));
    }

    #[test]
    fn repeated_questions_are_kept_in_order() {
        let book = temp_document("repeat");
        let args = [
            book.as_str(),
            "-p",
            "who died?",
            "-p",
            "how many died?",
            "--json",
        ]
        .map(str::to_string);
        let options = parse_options(&args).expect("options");
        assert_eq!(options.questions, vec!["who died?", "how many died?"]);
        assert!(options.json);
        let _ = fs::remove_file(&book);
    }

    #[test]
    fn a_positional_question_still_works() {
        let book = temp_document("positional");
        let args = [book.as_str(), "who", "died?"].map(str::to_string);
        let options = parse_options(&args).expect("options");
        assert_eq!(options.questions, vec!["who died?"]);
        let _ = fs::remove_file(&book);
    }

    #[test]
    fn a_prompt_can_name_its_document() {
        let dir = std::env::temp_dir().join(format!("rheo-docq-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let book = dir.join("My Book.txt");
        fs::write(&book, "text").expect("book");
        let escaped = book.display().to_string().replace(' ', "\\ ");
        let question = format!("Who died? Use the file:  {escaped} ");
        let (path, cleaned) = document_in_question(&question).expect("document");
        assert_eq!(path, book);
        assert_eq!(cleaned, "Who died?");

        let args = ["-p".to_string(), question.clone()];
        let options = parse_options(&args).expect("options");
        assert_eq!(options.document, book.display().to_string());
        assert_eq!(options.questions, vec!["Who died?"]);

        let options = parse_options(std::slice::from_ref(&question)).expect("positional options");
        assert_eq!(options.document, book.display().to_string());
        assert_eq!(options.questions, vec!["Who died?"]);

        let with_positional = ["other.txt".to_string(), "-p".to_string(), question];
        let options = parse_options(&with_positional).expect("positional wins");
        assert_eq!(options.document, "other.txt");
        assert_eq!(options.questions, vec!["Who died?"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_word_without_a_path_is_not_a_document() {
        assert!(document_in_question("How do I create a file: hello cat?").is_none());
        assert!(document_in_question("Update the profile: alice").is_none());
    }

    #[test]
    fn a_multi_sentence_prompt_is_routed_to_the_last_interrogative() {
        assert!(has_multiple_sentences(
            "Stilgar killed Agarves. Who did he serve?"
        ));
        assert!(!has_multiple_sentences("Who killed Agarves?"));
    }

    #[test]
    fn scoped_questions_route_to_discovery() {
        assert!(asks_scoped("who died in chapter 5"));
        assert!(asks_scoped(
            "do the feel events remain the same in pages 1 60"
        ));
        assert!(asks_scoped("what changed in chapter 2"));
        assert!(!asks_scoped("who are the main characters?"));
    }

    #[test]
    fn in_the_book_strips_without_triggering_authorship() {
        assert_eq!(
            strip_in_book_cue("How many people died in the book?"),
            "How many people died?"
        );
        assert_eq!(strip_in_book_cue("Who died in this document?"), "Who died?");
        assert_eq!(
            strip_in_book_cue("Who wrote this book?"),
            "Who wrote this book?"
        );
    }

    #[test]
    fn suggest_intent_auto_enables_without_false_positives() {
        assert_eq!(
            strip_suggest_intent("suggest how to create a file with \"hello cat\" in bash"),
            Some("how to create a file with \"hello cat\" in bash".to_string())
        );
        assert_eq!(
            strip_suggest_intent("Can you suggest a way to sort ls by name?"),
            Some("how to sort ls by name?".to_string())
        );
        assert_eq!(
            strip_suggest_intent("How might I create a file in bash?"),
            Some("how to create a file in bash?".to_string())
        );
        assert_eq!(
            strip_suggest_intent("What if I want to create a file in bash?"),
            Some("how to create a file in bash?".to_string())
        );
        assert_eq!(
            strip_suggest_intent("What do you suggest?"),
            Some(String::new())
        );
        assert_eq!(strip_suggest_intent("What can I ask?"), Some(String::new()));
        assert!(strip_suggest_intent("What if Stilgar had not killed Agarves?").is_none());
        assert!(strip_suggest_intent("Who suggested that?").is_none());
        assert!(strip_suggest_intent("The book suggests using cat.").is_none());
    }

    #[test]
    fn conjoined_questions_split_but_noun_phrases_do_not() {
        assert_eq!(
            split_conjoined_questions("How did Namri die and who killed Namri?"),
            vec!["How did Namri die", "who killed Namri?"]
        );
        assert_eq!(
            split_conjoined_questions("Who are Namri and Duncan Idaho?"),
            vec!["Who are Namri and Duncan Idaho?"]
        );
        assert_eq!(
            split_conjoined_questions("What is ownership and what is a closure?"),
            vec!["What is ownership", "what is a closure?"]
        );
    }

    #[test]
    fn a_document_title_cue_is_not_an_entity() {
        assert_eq!(
            strip_document_title(
                "who killed Namri in Dune?",
                "/books/Frank Herbert.-.Children of Dune.pdf"
            ),
            "who killed Namri?"
        );
        assert_eq!(
            strip_document_title("who is Paul Atreides?", "/books/Children of Dune.pdf"),
            "who is Paul Atreides?"
        );
    }

    #[test]
    fn a_transposed_name_matches_one_entity() {
        let entities = vec![Entity {
            id: "namri".to_string(),
            display: "Namri".to_string(),
            aliases: vec![vec!["namri".to_string()], vec!["namri's".to_string()]],
        }];
        assert_eq!(
            transposed_entity("Narmi", &entities),
            Some("Namri".to_string())
        );
        assert_eq!(transposed_entity("Bohr", &entities), None);
    }

    #[test]
    fn infers_scope_quantifiers() {
        assert_eq!(
            inferred_quantifier("does any of the books talk about gold?", Some("books")),
            Some((false, "talk about gold?".to_string()))
        );
        assert_eq!(
            inferred_quantifier("do all of the books mention multiplication?", Some("books")),
            Some((true, "mention multiplication?".to_string()))
        );
        assert_eq!(
            inferred_quantifier("who was possessed?", Some("books")),
            None
        );
    }

    #[test]
    fn lexicons_resolve_from_a_checkout() {
        let Some((wordnet, _verbnet)) = find_lexicons() else {
            eprintln!("skip: no lexicons on this machine");
            return;
        };
        assert!(wordnet.join("data.noun").is_file(), "{}", wordnet.display());
    }

    #[test]
    fn an_alias_is_a_phrase_not_a_token() {
        let paul = Entity {
            id: "paul".to_string(),
            display: "Paul Atreides".to_string(),
            aliases: vec![vec!["the".to_string(), "preacher".to_string()]],
        };
        assert!(!mentions_entity(
            "The Fremen emitted one outraged squeal.",
            &paul
        ));
        assert!(mentions_entity("The Preacher spoke.", &paul));
        assert!(mentions_entity("Paul Atreides spoke.", &paul));
    }

    #[test]
    fn a_quote_must_be_on_its_page() {
        let pages = vec![Page {
            number: 1,
            text: "Paul is dead.\nAlia watched.".to_string(),
        }];
        assert!(quote_on_page(&pages, 1, "Paul is dead"));
        assert!(quote_on_page(&pages, 1, "Paul   is dead"));
        assert!(!quote_on_page(&pages, 1, "Namri is dead"));
        assert!(!quote_on_page(&pages, 2, "Paul is dead"));
        assert!(!quote_on_page(&pages, 1, ""));
    }

    #[test]
    fn a_proof_report_rejects_an_unattested_row() {
        let pages = vec![Page {
            number: 1,
            text: "Paul is dead.".to_string(),
        }];
        let unbacked = vec![EntityRow {
            id: "paul".to_string(),
            display: "Paul".to_string(),
            mentions: 1,
            page: 1,
            quote: "Namri is dead".to_string(),
        }];
        let report = ProofReport::check(&pages, &unbacked, &[], &[], &BTreeMap::new());
        assert!(!report.ok());
        assert_eq!(report.failures[0].reason, "quote not on page");
        assert_eq!(report.failures[0].kind, "entity");

        let backed = vec![EntityRow {
            id: "paul".to_string(),
            display: "Paul".to_string(),
            mentions: 1,
            page: 1,
            quote: "Paul is dead".to_string(),
        }];
        let report = ProofReport::check(&pages, &backed, &[], &[], &BTreeMap::new());
        assert!(report.ok(), "{:?}", report.failures);
        assert_eq!(report.checked, 1);
    }

    #[test]
    fn an_expected_answer_is_a_subset() {
        let actual: serde_json::Value = serde_json::from_str(
            r#"{"status":"answer","rows":[{"page":1,"quote":"Paul is dead"}],"count":null}"#,
        )
        .expect("actual");
        let expected: serde_json::Value =
            serde_json::from_str(r#"{"status":"answer","rows":[{"page":1}]}"#).expect("expected");
        subset(&expected, &actual, "").expect("subset matches");
        let wrong: serde_json::Value =
            serde_json::from_str(r#"{"rows":[{"page":2}]}"#).expect("wrong");
        let error = subset(&wrong, &actual, "").expect_err("wrong page");
        assert!(error.contains("rows[0].page"), "{error}");
    }
}
