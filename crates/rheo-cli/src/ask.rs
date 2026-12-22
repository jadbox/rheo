//! `rheo ask`: a cited narrative question surface.
//!
//! This is a pilot, not a general reader. It supports the entity and event
//! questions declared by a document profile. Every row carries a page or a
//! method. The answer is a table plus caveats, not a free-form paragraph.

pub(crate) use rheo_read::reader::{Page, pages as parse_pages};
use rheo_reason::candidates::{
    Attestation, Candidate, CandidateSource, GateDecision, gate, normalize,
};
use rheo_reason::canonical::fnv1a64;
use rheo_reason::form_spec::{FormCatalog, FormSpec};
use rheo_reason::higher_form::{FormAtom, HigherForm, form_key};
use rheo_reason::json::Json;
use rheo_reason::reader_cert;
use rheo_reason::realize::realize_answer;
use rheo_reason::translator::Lexicon;
use rheo_reason::{evaluate, parse_program};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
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

#[derive(Clone, Default)]
struct Options {
    document: String,
    /// Two or more named documents compared in one scope (8.4). Empty for a
    /// single-document question.
    compare: Vec<String>,
    /// The library entry the resolver picked, when the document came from the
    /// global library (not an explicit path).
    library_entry: Option<String>,
    /// The document was an implicit global-library guess (not an explicit
    /// folder/reader/file), so multi-book retrieval may replace it.
    library_implicit: bool,
    /// Shape model version that proposed the library candidate order, if any.
    model_id: Option<String>,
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
    /// Suppress the library source/attribution and extraction progress.
    quiet: bool,
    /// The ask ledger built for this invocation's document, keyed by
    /// (document hash, roster hash): every `-p` question reuses one build
    /// instead of rebuilding index+graph per question.
    ledger: Option<(u64, u64, std::sync::Arc<rheo_read::ask_ledger::AskLedger>)>,
}

impl Options {
    /// One progress decision for the whole question: `--quiet`/`--json` are
    /// silent, a terminal gets an updating line, a pipe gets start/finish.
    fn progress(&self) -> rheo_host::DocProgress {
        rheo_host::DocProgress::detect(self.quiet, self.json)
    }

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

use rheo_effect::collapse_whitespace;

/// Run pre-ledger plugins (math first) before any document resolution.
pub(crate) fn pre_resolve(args: &[String]) -> Result<Option<ExitCode>, String> {
    // A multi-question invocation answers each question in `ask_command`, so
    // one question's pre answer cannot swallow the rest.
    if multiple_questions(args) {
        return Ok(None);
    }
    let (args, seed) = extract_seed(args)?;
    let Some(mut prompt) = crate::agent::prompt(&args) else {
        return Ok(None);
    };
    if let Some(seed) = seed {
        prompt.push_str(&format!(" seed {seed}"));
    }
    let build_root = args
        .windows(2)
        .find(|pair| pair[0] == "--root")
        .map(|pair| PathBuf::from(&pair[1]));
    let json = args.iter().any(|arg| arg == "--json")
        || crate::agent::prompt(&args)
            .is_some_and(|prompt| rheo_host::reflect::wants_json(&prompt));
    if let Some(code) = crate::code_prompts::maybe_build(&prompt, build_root.as_deref(), json)? {
        return Ok(Some(code));
    }
    if let Some(code) = crate::code_prompts::maybe_update_function(&args, &prompt)? {
        return Ok(Some(code));
    }
    if let Some(code) = crate::code_prompts::maybe_fix_drift(&args, &prompt)? {
        return Ok(Some(code));
    }
    if let Some(code) = crate::code_prompts::maybe_remove_impact(&args, &prompt)? {
        return Ok(Some(code));
    }
    if let Some(code) = crate::code_prompts::maybe_program_plan(&prompt, json)? {
        return Ok(Some(code));
    }
    // A typed construction request owns the sentence, even when its page names
    // a roll: `make a rust web server ... [Roll 2d6]` is a server, not a roll.
    if rheo_build::recognizes(&prompt) {
        return Ok(None);
    }
    // A request that names a code artifact is the code path's, even when a word
    // in it matches a library title: `typescript` must not become a book.
    // `code_request` is a routing predicate; the builder or the adapter still
    // refuses an artifact it cannot construct.
    if rheo_build::code_request(&prompt) {
        return Ok(None);
    }
    if let Some(answer) = rheo_host::environment::answer(&prompt, build_root.as_deref()) {
        if json {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "status": "ok",
                    "kind": "environment",
                    "basis": "Observed",
                    "answer": answer,
                }))
                .map_err(|error| error.to_string())?
            );
        } else {
            println!("{answer}");
        }
        return Ok(Some(ExitCode::SUCCESS));
    }
    let registry = crate::plugin_host::CliRegistry::load();
    let Some(output) = registry.resolve_pre(&crate::plugin_host::PreContext {
        question: &prompt,
        document: None,
    }) else {
        return Ok(None);
    };
    if json {
        println!("{}", output.json);
    } else {
        println!("{}", output.text);
    }
    Ok(Some(ExitCode::from(output.exit)))
}

/// A `--seed N` flag is a reproducible sample, not part of the sentence. The
/// plugin sees it as a trailing `seed N`, so the prose form remains an alias.
fn extract_seed(args: &[String]) -> Result<(Vec<String>, Option<u64>), String> {
    let mut out = Vec::with_capacity(args.len());
    let mut seed = None;
    let mut at = 0usize;
    while at < args.len() {
        let arg = &args[at];
        if arg == "--seed" {
            let value = args
                .get(at + 1)
                .ok_or_else(|| "`--seed` requires a number".to_string())?;
            seed = Some(
                value
                    .parse()
                    .map_err(|_| "`--seed` requires a number".to_string())?,
            );
            at += 2;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--seed=") {
            seed = Some(
                value
                    .parse()
                    .map_err(|_| "`--seed` requires a number".to_string())?,
            );
            at += 1;
            continue;
        }
        out.push(arg.clone());
        at += 1;
    }
    Ok((out, seed))
}

fn multiple_questions(args: &[String]) -> bool {
    args.iter()
        .filter(|arg| matches!(arg.as_str(), "-p" | "--question") || arg.starts_with("--question="))
        .count()
        > 1
}

/// A construction the grammar does not recognize is answered by the goal
/// boundary in `ask_one`, before any source is resolved. A recognized goal is
/// still the build plugin's plan and refuses nothing here.
/// A prose replace is the same certificate on the CLI and the service: parse,
/// guard the path under `--root`, plan, verify, write, print the envelope.
fn maybe_transform(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some(common) = crate::route::parse_common(args)? else {
        return Ok(None);
    };
    let request = match rheo_code::transform::intent::parse(&common.prompt) {
        Ok(request) => request,
        Err(refusal) if refusal.code != "intent_shape" => {
            return Ok(Some(transform_refusal(&common, refusal)));
        }
        Err(_) => return Ok(None),
    };
    // This route rewrites a cited word; a flag it does not read is a typo.
    if let Some(flag) = common.rest.first() {
        return Err(format!("unknown option `{flag}`"));
    }
    let root = common.root.clone().unwrap_or_else(|| PathBuf::from("."));
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;
    let target = match rheo_tool::policy::guard_path(&root, &request.path) {
        Ok(target) => target,
        Err(reason) => {
            return Ok(Some(transform_refusal(
                &common,
                rheo_code::transform::Refusal::new("path", reason),
            )));
        }
    };
    let cited = request.path.display().to_string();
    let matcher = rheo_code::transform::matcher::Matcher::exact_word(request.find.clone());
    let plan = match rheo_code::transform::plan_cited(
        &target,
        Path::new(&cited),
        matcher,
        &request.replace,
        1000,
    ) {
        Ok(plan) => plan,
        Err(refusal) => return Ok(Some(transform_refusal(&common, refusal))),
    };
    let write = request.write
        || args
            .iter()
            .any(|arg| matches!(arg.as_str(), "--write" | "--yes" | "-y"));
    let (certificate, applied) = if write {
        match rheo_code::transform::apply_to_path(&plan) {
            Ok(certificate) => (certificate, true),
            Err(refusal) => return Ok(Some(transform_refusal(&common, refusal))),
        }
    } else {
        match rheo_code::transform::apply(&plan, &plan.before_text) {
            Ok(certificate) => (certificate, false),
            Err(refusal) => return Ok(Some(transform_refusal(&common, refusal))),
        }
    };
    if common.json {
        crate::json_out::print_json_text(&certificate.envelope(&cited, applied), &root);
    } else if applied {
        println!(
            "patched: {cited} ({} matches)",
            certificate.spec.matches.len()
        );
        print!("{}", certificate.diff);
    } else {
        println!(
            "proposed: {cited} ({} matches); add `and overwrite` or --write to apply",
            certificate.spec.matches.len()
        );
        print!("{}", certificate.diff);
    }
    Ok(Some(ExitCode::SUCCESS))
}

fn transform_refusal(
    common: &crate::route::Common,
    refusal: rheo_code::transform::Refusal,
) -> ExitCode {
    if common.json {
        let target = common
            .root
            .clone()
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let value = serde_json::json!({
            "status": "refused",
            "reason_code": refusal.code,
            "reason": refusal.detail,
        });
        let _ = crate::json_out::print_compact(value, &target);
    } else {
        println!("refused: {refusal}");
    }
    ExitCode::from(2)
}

fn maybe_construct(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some(common) = crate::route::parse_common(args)? else {
        return Ok(None);
    };
    let crate::route::Request::Construct { prompt } = crate::route::classify(&common.prompt) else {
        return Ok(None);
    };
    if rheo_build::recognizes(&crate::plugin_host::clean_action_prompt(&prompt)) {
        return Ok(None);
    }
    let json = common.json || rheo_host::reflect::wants_json(&prompt);
    let mut options = Options {
        document: String::new(),
        questions: vec![prompt],
        json,
        ..Options::default()
    };
    Ok(Some(ExitCode::from(ask_one(&mut options)?)))
}

/// The MCP `ask` tool is advertised read-only: it must not reach any CLI route
/// that writes, executes a construct, repairs, or rewrites a source. Return a
/// named refusal for those prompts before the shared ask router runs.
pub(crate) fn read_only_refusal(question: &str) -> Option<&'static str> {
    let trimmed = question.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("build ") && lower.contains(" into ") {
        return Some("`build` writes files; use `move` or `generate_code`");
    }
    if lower.starts_with("write ")
        && (trimmed.contains(':')
            || lower.contains(" to ")
            || lower.contains(" into ")
            || lower.contains(" file "))
    {
        return Some("`write` mutates files; use `change` or `move`");
    }
    if lower.contains(" and overwrite") || lower.contains(" and save") {
        return Some(
            "overwrite/save mutates files; use `change` with `write: true` instead of read-only `ask`",
        );
    }
    if let Ok(request) = rheo_code::transform::intent::parse(trimmed)
        && request.write
    {
        return Some("replace-and-overwrite mutates files; use `change` with `write: true`");
    }
    if plugin_lsp::read_only_query(trimmed) {
        return None;
    }
    match crate::route::classify(trimmed) {
        crate::route::Request::Question { .. } => None,
        crate::route::Request::Repair { .. } => {
            Some("repair mutates files; use the `fix` route through `move`")
        }
        crate::route::Request::Construct { .. } | crate::route::Request::Action { .. } => Some(
            "construction/action requests may mutate or execute; use `move`, `edit`, or `change`",
        ),
        crate::route::Request::Unsupported { .. } => {
            Some("code/action requests are outside read-only `ask`; use a write tool")
        }
    }
}

/// Unified single-task and `tasks.md` queue solver inside `rheo ask`.
/// Reuses `Operation::Edit` (`change`) for replacements so edits keep full
/// hash guards, snapshots, and undo backups; previews unless `--write`/`--apply`.
fn maybe_holon_ask(args: &[String]) -> Result<Option<ExitCode>, String> {
    let mut as_json = false;
    let mut write = false;
    let mut party = "default".to_string();
    let mut positionals = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => as_json = true,
            "--write" | "--apply" => write = true,
            "--party" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    party = p.clone();
                }
            }
            "--root" => {
                i += 1;
            }
            "--quiet" | "--explain" | "--why" | "--refresh" | "--suggest" | "--any" | "--all" => {}
            other if other.starts_with('-') => {
                i += 1;
            }
            other => positionals.push(other.to_string()),
        }
        i += 1;
    }
    let (source, question) = match positionals.as_slice() {
        [q] => (None, q.as_str()),
        [src, q] if Path::new(src).exists() || src.ends_with(".md") => {
            (Some(src.as_str()), q.as_str())
        }
        _ => return Ok(None),
    };
    let Some(intent) = rheo_host::holon_router::classify_task_intent(question, source) else {
        if source.is_none() && rheo_host::holon_router::looks_like_coding_task(question) {
            let root = std::env::current_dir().map_err(|error| format!("cwd: {error}"))?;
            let model_dir = rheo_host::privacy::model_dir_for(Some(&root));
            let diag = rheo_host::holon_router::diagnose_unsolved_task_at(
                question,
                Some(&root),
                model_dir.as_deref(),
            );
            if as_json {
                crate::json_out::print(
                    serde_json::json!({
                        "status": "refused",
                        "kind": "unknown",
                        "reason_code": diag.reason_code,
                        "reason": diag.summary,
                        "task": diag.task,
                        "missing": diag.missing,
                        "matched_plans": diag.matched_plans,
                        "inferred_spec": diag.inferred_spec,
                        "field": diag.field_summary,
                        "next": [diag.suggested_next],
                    }),
                    &root,
                )?;
            } else {
                println!("refused ({}): {}", diag.reason_code, diag.summary);
                if let Some(ref spec) = diag.inferred_spec {
                    println!("  target: {} ({})", spec.target, spec.source_basis);
                    println!("  inputs: {} ({})", spec.inputs, spec.source_basis);
                    println!("  outputs: {} ({})", spec.outputs, spec.source_basis);
                    println!("  self-verify tests: {}", spec.tests.join(", "));
                    for note in &spec.assumptions {
                        println!("  note: {note}");
                    }
                } else {
                    for item in &diag.missing {
                        println!("  - missing: {item}");
                    }
                }
                for plan in &diag.matched_plans {
                    println!(
                        "  - pattern [{}] `{}`: {}",
                        plan.activity,
                        plan.shape,
                        plan.skeleton.join(" -> ")
                    );
                }
                println!("next: {}", diag.suggested_next);
                println!("{}", diag.field_summary);
            }
            return Ok(Some(ExitCode::from(1)));
        }
        return Ok(None);
    };
    let root = std::env::current_dir().map_err(|error| format!("cwd: {error}"))?;
    match intent {
        rheo_host::holon_router::TaskIntent::Learn { path } => {
            let model_dir = rheo_host::privacy::model_dir_for(Some(&root))
                .unwrap_or_else(|| root.join("models"));
            let report =
                rheo_host::holon_router::learn_directory(&root, &model_dir, &party, &path)?;
            if as_json {
                crate::json_out::print(
                    serde_json::json!({
                        "status": "ok",
                        "kind": "learn",
                        "target": report.target,
                        "files_scanned": report.files_scanned,
                        "forms_enfolded": report.forms_enfolded,
                        "field": {
                            "latent": report.latent,
                            "active": report.active,
                            "quiescent": report.quiescent,
                        },
                        "digest": report.digest,
                    }),
                    &root,
                )?;
            } else {
                println!("{}", report.digest);
            }
            Ok(Some(ExitCode::SUCCESS))
        }
        rheo_host::holon_router::TaskIntent::RecallRules => {
            let rules = rheo_host::holon_router::recall_causal_rules(&root, &party)?;
            let field = rheo_host::privacy::model_dir_for(Some(&root))
                .map(|dir| rheo_host::holon_router::render_field_summary(&dir))
                .unwrap_or_default();
            if as_json {
                let (latent, active, quiescent) = rheo_host::privacy::model_dir_for(Some(&root))
                    .and_then(|dir| rheo_host::privacy::field_counts(&dir).ok())
                    .unwrap_or((0, 0, 0));
                crate::json_out::print(
                    serde_json::json!({
                        "status": "ok",
                        "kind": "recall_rules",
                        "party": party,
                        "count": rules.len(),
                        "rules": rules,
                        "field": {"latent": latent, "active": active, "quiescent": quiescent},
                    }),
                    &root,
                )?;
            } else {
                println!(
                    "{}",
                    rheo_host::holon_router::render_causal_rules(&rules, &party)
                );
                if !field.is_empty() {
                    println!("{field}");
                }
            }
            Ok(Some(ExitCode::SUCCESS))
        }
        rheo_host::holon_router::TaskIntent::Compare { left, right } => {
            let lp = if Path::new(&left).is_absolute() {
                PathBuf::from(&left)
            } else {
                root.join(&left)
            };
            let rp = if Path::new(&right).is_absolute() {
                PathBuf::from(&right)
            } else {
                root.join(&right)
            };
            let lt = fs::read_to_string(&lp)
                .map_err(|error| format!("compare: {}: {error}", lp.display()))?;
            let rt = fs::read_to_string(&rp)
                .map_err(|error| format!("compare: {}: {error}", rp.display()))?;
            let report = rheo_host::holon_router::compare_sources(&left, &lt, &right, &rt);
            if as_json {
                crate::json_out::print(
                    serde_json::json!({
                        "status": "ok",
                        "kind": "compare",
                        "left": left,
                        "right": right,
                        "constructive": report.constructive,
                        "destructive": report.destructive,
                        "left_only": report.left_only,
                        "right_only": report.right_only,
                    }),
                    &lp,
                )?;
            } else {
                let rendered = rheo_host::holon_router::render_interference(&report);
                if rendered.is_empty() {
                    println!("compare: {left} vs {right} (no extracted claims)");
                } else {
                    println!("compare: {left} vs {right}\n{rendered}");
                }
            }
            Ok(Some(if report.destructive.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(2)
            }))
        }
        rheo_host::holon_router::TaskIntent::Check { path } => {
            let full = if Path::new(&path).is_absolute() {
                PathBuf::from(&path)
            } else {
                root.join(&path)
            };
            let exists = full.exists();
            if as_json {
                crate::json_out::print(
                    serde_json::json!({
                        "status": if exists { "ok" } else { "refused" },
                        "kind": "check",
                        "path": path,
                        "exists": exists,
                    }),
                    &full,
                )?;
            } else if exists {
                println!("exists: {path}");
            } else {
                println!("missing: {path}");
            }
            Ok(Some(if exists {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }))
        }
        rheo_host::holon_router::TaskIntent::Replace { path, old, new } => {
            let op = crate::operations::Operation::Edit(crate::operations::EditArgs {
                path: Some(path),
                symbol: None,
                content: String::new(),
                old_string: Some(old),
                new_string: Some(new),
                replace_all: false,
                snapshot_files: Vec::new(),
                goal: None,
                intent: Some("ask task replace".to_string()),
                base: None,
                suite: None,
                red_before: "optional".to_string(),
                root: Some(root.to_string_lossy().to_string()),
                edits: Vec::new(),
                create: false,
                is_patch: false,
                write,
                suggest: false,
                json: as_json,
            });
            let result = crate::operations::execute_in_process(&op)?;
            print!("{}", result.stdout);
            eprint!("{}", result.stderr);
            match result.code {
                Ok(code) => Ok(Some(code)),
                Err(error) => {
                    if as_json {
                        crate::json_out::print(
                            serde_json::json!({
                                "status": "refused",
                                "kind": "replace",
                                "reason": error,
                            }),
                            &root,
                        )?;
                    } else {
                        eprintln!("refused: {error}");
                    }
                    Ok(Some(ExitCode::from(1)))
                }
            }
        }
        rheo_host::holon_router::TaskIntent::SolveQueue { path, all, id } => {
            let tasks_path = if Path::new(&path).is_absolute() {
                PathBuf::from(&path)
            } else {
                root.join(&path)
            };
            let text = fs::read_to_string(&tasks_path)
                .map_err(|error| format!("task queue: {}: {error}", tasks_path.display()))?;
            let items = rheo_host::holon_router::parse_tasks_md(&text);
            if all && id.is_none() {
                let batch = rheo_host::holon_router::run_task_batch(
                    &root,
                    Some(&tasks_path),
                    &items,
                    write,
                    &party,
                )?;
                if as_json {
                    crate::json_out::print(
                        serde_json::json!({
                            "status": if batch.failed > 0 { "failed" } else if batch.passed > 0 { "passed" } else { "preview" },
                            "kind": "task_batch",
                            "passed": batch.passed,
                            "failed": batch.failed,
                            "previewed": batch.previewed,
                            "stopped_at": batch.stopped_at,
                            "digest": batch.digest,
                            "reports": batch.reports,
                            "tasks_file": tasks_path.display().to_string(),
                        }),
                        &tasks_path,
                    )?;
                } else {
                    println!("{}", batch.digest);
                }
                return Ok(Some(if batch.failed > 0 {
                    ExitCode::from(1)
                } else {
                    ExitCode::SUCCESS
                }));
            }
            let selected = if let Some(ref target_id) = id {
                items
                    .into_iter()
                    .find(|item| item.id.eq_ignore_ascii_case(target_id))
                    .ok_or_else(|| {
                        format!(
                            "task queue: id `{target_id}` not found in {}",
                            tasks_path.display()
                        )
                    })?
            } else {
                items
                    .into_iter()
                    .find(|item| item.status != "done")
                    .ok_or_else(|| {
                        format!("task queue: no open task in {}", tasks_path.display())
                    })?
            };
            let report = rheo_host::holon_router::run_task_item_for_party(
                &root,
                Some(&tasks_path),
                &selected,
                write,
                &party,
            )?;
            if as_json {
                crate::json_out::print(
                    serde_json::json!({
                        "status": report.status,
                        "kind": "task",
                        "id": report.id,
                        "title": selected.title,
                        "action": report.action,
                        "command": report.command,
                        "witness": report.witness,
                        "self_heal": report.self_heal,
                        "updated_file": report.updated_file,
                        "tasks_file": tasks_path.display().to_string(),
                    }),
                    &tasks_path,
                )?;
            } else {
                println!("task {} ({}): {}", report.id, report.status, selected.title);
                if let Some(action) = &report.action {
                    println!("action: {action}");
                }
                if let Some(cmd) = &report.command {
                    println!("falsifier: `{cmd}`");
                }
                println!("witness: {}", report.witness);
                if let Some(heal) = &report.self_heal {
                    println!(
                        "self-heal: {}({}) — {}",
                        heal.action_kind, heal.argument, heal.rationale
                    );
                }
                if report.updated_file {
                    println!("updated: {}", tasks_path.display());
                }
            }
            Ok(Some(if report.status == "failed" {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }))
        }
    }
}

pub(crate) fn ask_command(args: &[String]) -> Result<ExitCode, String> {
    // A bare document name is resolved under `--root`, the sandbox the user
    // named; the handlers all see the absolute path.
    let args = absolutize_documents(args);
    // A JSON directive is syntax, not prompt content: strip it before any
    // route sees the sentence, and carry the mode as the `--json` flag.
    let json_directive = args.iter().any(|arg| rheo_host::reflect::wants_json(arg));
    let mut normalized: Vec<String> = if json_directive {
        let mut out = Vec::with_capacity(args.len() + 1);
        if !args.iter().any(|arg| arg == "--json") {
            out.push("--json".to_string());
        }
        for arg in args {
            if arg.starts_with('-') || Path::new(&arg).is_file() {
                out.push(arg);
            } else {
                let stripped = rheo_host::reflect::strip_json_directive(&arg);
                if !stripped.trim().is_empty() {
                    out.push(stripped);
                } else {
                    out.push(arg);
                }
            }
        }
        out
    } else {
        args
    };
    let args = normalized.as_mut_slice();
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        print_help();
        return Ok(ExitCode::SUCCESS);
    }
    if args
        .iter()
        .any(|arg| rheo_reason::propositional::truth_query(arg).is_some())
        && let Ok(options) = parse_options(args)
        && options.constants.is_none()
        && options.map_path.is_none()
        && options.questions.len() == 1
        && let Some(statement) = rheo_reason::propositional::truth_query(&options.questions[0])
    {
        let text = load_document_with_progress(
            &options.document,
            options.cache_dir.as_deref(),
            options.refresh,
            options.progress(),
        )?;
        return Ok(ExitCode::from(emit_propositional_answer(
            &options, &text, &statement,
        )));
    }
    if let Some(code) = crate::tool_exec::maybe_tool(args)? {
        return Ok(code);
    }
    if let Some(code) = crate::image::maybe_image_prompt(args)? {
        return Ok(code);
    }
    if let Some(code) = maybe_holon_ask(args)? {
        return Ok(code);
    }
    if let Some(code) = maybe_transform(args)? {
        return Ok(code);
    }
    if let Some(code) = crate::spec::maybe_spec(args)? {
        return Ok(code);
    }
    if let Some(code) = crate::summary::maybe_summary(args)? {
        return Ok(code);
    }
    if let Some(code) = crate::code_prompts::maybe_file_prompt(args)? {
        return Ok(code);
    }
    if let Some(code) = maybe_cross_order_question(args)? {
        return Ok(ExitCode::from(code));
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
    if let Some(code) = crate::complex_answer::maybe_answer(args)? {
        return Ok(code);
    }
    if let Some(code) = crate::writing::maybe_answer(args)? {
        return Ok(code);
    }
    if let Some(code) = crate::domain_answer::maybe_answer(args)? {
        return Ok(code);
    }
    if let Some(code) = maybe_construct(args)? {
        return Ok(code);
    }
    if let Some(code) = maybe_library_howto(args)? {
        return Ok(code);
    }
    if let Some(code) = crate::agent::maybe_run_ask(args)? {
        return Ok(code);
    }
    // `report ./` is the read-only project inventory, not a document question;
    // `optimize` and `simplify` are the combined operation, read-only until
    // `--write` (or `and save`/`and overwrite`). `condense <file>` is the same
    // operation; `condense <dir>` stays the two-remedy refusal because the
    // directory has no single prose/code effect.
    if let Some(code) = crate::project::maybe_report(args)? {
        return Ok(code);
    }
    if let Some(code) = crate::core::maybe_core(args)? {
        return Ok(code);
    }
    if let Some(code) = crate::project::maybe_pack(args)? {
        return Ok(code);
    }
    if let Some(code) = crate::project::maybe_ambiguous_condense(args)? {
        return Ok(code);
    }
    if let Some(code) = maybe_route_target(args)? {
        return Ok(code);
    }
    let mut options = parse_options(args)?;
    if options.constants.is_some() || options.map_path.is_some() {
        return Ok(ExitCode::from(ask_join(&options)?));
    }
    if options.constants.is_none()
        && options.map_path.is_none()
        && options.questions.len() == 1
        && let Some(statement) = rheo_reason::propositional::truth_query(&options.questions[0])
    {
        let text = load_document_with_progress(
            &options.document,
            options.cache_dir.as_deref(),
            options.refresh,
            options.progress(),
        )?;
        return Ok(ExitCode::from(emit_propositional_answer(
            &options, &text, &statement,
        )));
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
    let mut session_seed: Option<u64> = None;
    for question in &mut options.questions {
        let (remaining, found_seed) = rheo_host::soft::extract_seed(question);
        if let Some(found) = found_seed {
            eprintln!("soft fact: {found}");
            session_seed = Some(found.seed);
        }
        let (remaining, facts, asserted) = rheo_host::soft::extract_all(&remaining);
        for fact in &facts {
            eprintln!("soft fact: {fact}");
        }
        for fact in &asserted {
            eprintln!("soft fact: {fact}");
        }
        soft.extend(facts);
        assertions.extend(asserted);
        *question = remaining;
        if let Some(seed) = session_seed
            && rheo_probability::recognizes(question)
            && !question.to_lowercase().contains("seed")
        {
            question.push_str(&format!(" seed {seed}"));
        }
    }
    for question in &mut options.questions {
        *question = rheo_host::soft::apply(question, &soft);
    }
    autocorrect_questions(&mut options);
    if !assertions.is_empty() {
        let source = load_document_with_progress(
            &options.document,
            options.cache_dir.as_deref(),
            options.refresh,
            options.progress(),
        )
        .ok();
        for question in &mut options.questions {
            let Some(matched) = rheo_host::soft::match_question(question, &assertions) else {
                continue;
            };
            let fact = matched.assertion;
            if source
                .as_deref()
                .is_some_and(|text| rheo_host::soft::known_or_conflict(text, fact))
            {
                continue;
            }
            print_soft_answer(
                question,
                fact,
                matched.agrees,
                options.json,
                &options.document,
            );
            *question = String::new();
        }
    }
    let mut questions = std::mem::take(&mut options.questions);
    // `--suggest` with no question asks the document what it can answer: the
    // empty question is the request, so it must reach the speaker instead of
    // being skipped as a blank positional (the silent-zero bug).
    if options.suggest && questions.iter().all(|question| question.trim().is_empty()) {
        questions = vec![String::new()];
    }
    let mut failed = false;
    // A contradiction is 2, not a generic failure: keep the worst code.
    let mut severity = 0u8;
    for question in questions {
        if question.trim().is_empty() && !options.suggest {
            continue;
        }
        options.questions = vec![question.clone()];
        // S11 spatial: the circle premises were stripped above as soft
        // assertions; reconstruct them with the surviving question so the
        // orientation inquiry sees the whole problem it was asked.
        if options.library_entry.is_some() && (!assertions.is_empty() || !soft.is_empty()) {
            // Premise sentences re-enter together: kind assertions and soft
            // facts alike (a speech attribution is extracted as a soft
            // fact, and the attribution binder needs its sentence).
            let premise_text = format!(
                "{}. {}",
                assertions
                    .iter()
                    .map(|fact| fact.sentence.as_str())
                    .chain(soft.iter().map(|fact| fact.sentence.as_str()))
                    .collect::<Vec<_>>()
                    .join(". "),
                question
            );
            if let Some(circle) = rheo_reason::inquiry::parse_circle_question(&premise_text)
                && let Some(code) = answer_circle(&options, &circle)
            {
                failed |= code != 0;
                continue;
            }
            if let Some(attribution) =
                rheo_reason::inquiry::parse_attribution_question(&premise_text)
            {
                options.questions = vec![premise_text];
                failed |= answer_attribution(&options, &attribution) != 0;
                continue;
            }
            // Same reconstruction for a clarification answer: the asserted
            // kind sentence re-enters as a cited session fact beside the
            // lexicon's (12.3), so an unbound term the user just supplied
            // no longer disconnects.
            let premise_text = format!(
                "{}. {}",
                assertions
                    .iter()
                    .map(|fact| fact.sentence.as_str())
                    .chain(soft.iter().map(|fact| fact.sentence.as_str()))
                    .collect::<Vec<_>>()
                    .join(". "),
                question
            );
            if let Some((left, right)) =
                rheo_reason::inquiry::parse_similarity_question(&premise_text)
            {
                options.questions = vec![premise_text];
                failed |= answer_similarity(&options, &left, &right) != 0;
                continue;
            }
        }
        let code = ask_one(&mut options)?;
        if !options.json
            && code == 0
            && should_observe_inline_ledger()
            && let Some((participation, _)) = observe_options_prompt(&options, None)
        {
            let witness = format!(
                "answer_text:{:016x}",
                rheo_effect::document_hash(options.question())
            );
            record_answer_outcome(&options, &participation, "verified", &witness);
        }
        failed |= code != 0;
        severity = severity.max(code);
    }
    Ok(ExitCode::from(u8::from(failed).max(severity)))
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
        if edits.is_empty() {
            return Err("no edits to apply".to_string());
        }
        plugin_lsp::preview_edits(edits)?;
        let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let mut by_file: std::collections::BTreeMap<std::path::PathBuf, Vec<plugin_lsp::TextEdit>> =
            std::collections::BTreeMap::new();
        for edit in edits {
            let path = edit
                .file
                .canonicalize()
                .unwrap_or_else(|_| edit.file.clone());
            let relative = path
                .strip_prefix(&canonical_root)
                .map(std::path::Path::to_path_buf)
                .unwrap_or_else(|_| {
                    edit.file
                        .strip_prefix(root)
                        .unwrap_or(&edit.file)
                        .to_path_buf()
                });
            by_file
                .entry(relative)
                .or_default()
                .push(plugin_lsp::TextEdit {
                    range: edit.range,
                    new_text: edit.replacement.clone(),
                });
        }
        let mut rows = Vec::new();
        let mut written = Vec::new();
        for (relative, file_edits) in by_file {
            let full = canonical_root.join(&relative);
            let before = std::fs::read_to_string(&full)
                .map_err(|error| format!("{}: {error}", full.display()))?;
            let after = plugin_lsp::apply_edits(&before, &file_edits)?;
            let line = file_edits
                .first()
                .map(|edit| edit.range.start.line as usize + 1)
                .unwrap_or(1);
            rows.push(
                rheo_code::proposal::Change::new(
                    rheo_code::proposal::Kind::Update,
                    rheo_code::proposal::Citation::new(
                        relative.clone(),
                        line,
                        "machine-applicable code edit",
                    ),
                    rheo_code::proposal::Citation::new(relative.clone(), line, "edit"),
                    format!("apply edits to {}", relative.display()),
                    rheo_code::proposal::ProposalBasis::Observed,
                    Default::default(),
                    rheo_code::proposal::Oracle::Command("cargo test --quiet".to_string()),
                )
                .with_files(vec![rheo_code::proposal::FileChange {
                    path: relative.clone(),
                    before: Some(before),
                    after: Some(after),
                }]),
            );
            written.push(full);
        }
        let plan = crate::plan::ChangePlan::new(rows);
        let expected = plan.plan_hash.clone();
        let paths = plan
            .rows
            .iter()
            .flat_map(|row| row.files.iter())
            .map(|file| file.path.display().to_string())
            .collect::<Vec<_>>();
        let spec = rheo_host::witness::OracleSpec::command(
            "compact-edit",
            "crate",
            vec![
                "cargo".to_string(),
                "test".to_string(),
                "--quiet".to_string(),
            ],
            paths,
            rheo_host::witness::BaselinePolicy::Strict,
            rheo_host::witness::RedRequirement::NotRequired,
        )
        .with_env(
            "CARGO_TARGET_DIR",
            canonical_root.join("target").display().to_string(),
        );
        crate::plan::apply_with_witness(
            &plan,
            &canonical_root,
            None,
            Some(&expected),
            &std::collections::BTreeSet::new(),
            &spec,
            Some(&[]),
        )
        .map_err(|refusal| {
            if refusal.code == "oracle" {
                format!("cargo test failed: {}", refusal.detail)
            } else {
                format!("{}: {}", refusal.code, refusal.detail)
            }
        })?;
        Ok(written)
    }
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
        // The library read is a cache by default: the second render is a graph
        // and derived-knowledge hit, not a rebuild.
        let reader_cache = cache
            .map(std::path::PathBuf::from)
            .unwrap_or_else(rheo_read::knowledge::default_cache_dir);
        let refresh = rest.iter().any(|a| a == "--refresh");
        let text_path = if doc_path.to_lowercase().ends_with(".pdf") {
            let progress = rheo_host::DocProgress::detect(
                rest.iter().any(|arg| arg == "--quiet"),
                rest.iter().any(|arg| arg == "--json"),
            );
            let text = load_document_with_progress(doc_path, cache, refresh, progress)?;
            discovery_text(&text, cache)?
        } else {
            doc_path.to_string()
        };
        let reader = reader_binary().ok_or_else(|| {
            "cannot find `rheo-read`; set RHEO_READ_BIN or build the workspace".to_string()
        })?;
        let lossy = rest.iter().any(|arg| arg == "--lossy");
        let build_cmd = |json_mode: bool| {
            let mut cmd = Command::new(&reader);
            rheo_effect::reader_contract(&mut cmd);
            cmd.arg(if lossy { "--condense" } else { "--compact" })
                .arg("--text")
                .arg(&text_path);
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
            cmd.arg("--cache").arg(&reader_cache);
            if json_mode {
                cmd.arg("--json");
            }
            cmd
        };
        let json_out = build_cmd(true)
            .output()
            .map_err(|error| format!("rheo-read: {error}"))?;
        if let Some(problem) = rheo_effect::stale_reader(&String::from_utf8_lossy(&json_out.stderr))
        {
            return Err(problem);
        }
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

/// One prose condensation through the same reader the optimize route uses.
/// It is public inside the crate so summarize/overview do not grow a second
/// reader invocation with a different cache or lexicon.
pub(crate) fn condense_prose(
    doc_path: &str,
    rest: &[String],
) -> Result<(u8, String, String), String> {
    rheo_simplify::ProseRunner::compact_prose(&CliProseRunner, doc_path, rest)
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
    // A single quoted prompt may open with its target:
    // `'@crates/foo compact'` is already `crates/foo compact`, so the path
    // becomes its own positional and the code router sees a directory.
    let positionals = leading_target_positionals(&common.positionals);
    // A document named in the prompt resolves under `--root`, not the cwd.
    let document = document_in_root(common.root.as_deref(), &prompt).or_else(|| {
        let root = common.root.as_deref()?;
        let first = positionals.first()?;
        let path = root.join(first);
        (path.is_file() && is_document_file(&path)).then(|| (path, prompt.clone()))
    });
    // A prompt that declares an assertion and asks its own yes/no question
    // belongs to the soft-assertion route, not to workspace compaction.
    if document.is_none() && rheo_host::soft::has_declared_match(&prompt) {
        return Ok(None);
    }
    // The shared request grammar classifies `.rhl` as a document (the
    // reader answers over programs too), so the rhl arm must accept both
    // target shapes — a File-only arm is unreachable for bare/@ targets
    // and every `.rhl` compact fell through to the prose route.
    let is_rhl = |path: &std::path::Path| {
        path.extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("rhl"))
    };
    let target = match common.request.targets.first() {
        Some(rheo_effect::Target::Dir(path)) if rheo_simplify::is_code_workspace_dir(path) => {
            rheo_simplify::TargetKind::CodeWorkspace(path.clone())
        }
        Some(rheo_effect::Target::File(path)) if rheo_simplify::is_code_file_path(path) => {
            rheo_simplify::TargetKind::CodeFile(path.clone())
        }
        Some(rheo_effect::Target::File(path)) if is_rhl(path) => {
            rheo_simplify::TargetKind::RhlProgram(path.clone())
        }
        Some(rheo_effect::Target::Document(path)) if is_rhl(path) => {
            rheo_simplify::TargetKind::RhlProgram(path.clone())
        }
        Some(rheo_effect::Target::Document(_)) => rheo_simplify::TargetKind::ProseDocument,
        Some(rheo_effect::Target::Function { file, .. }) => {
            rheo_simplify::TargetKind::CodeFile(file.clone())
        }
        Some(_) | None => {
            // A prompt-named document is the target; `--root` is the action
            // sandbox, not a code workspace, for a prose question.
            if document.is_some() {
                rheo_simplify::TargetKind::ProseDocument
            } else {
                rheo_simplify::detect_target_kind(common.root.as_deref(), &positionals, &prompt)
            }
        }
    };
    // The neutral 9.0 intent is the routing vocabulary; simplify refines a
    // `Question` into compact/audit, and the CLI's richer route is `Other`.
    let neutral = match rheo_simplify::classify_intent(&prompt) {
        rheo_simplify::AskIntent::Compact => rheo_effect::Intent::Compact,
        rheo_simplify::AskIntent::AuditLogic => rheo_effect::Intent::AuditLogic,
        rheo_simplify::AskIntent::Query => crate::route::classify(&prompt).intent(),
    };
    let intent = match neutral {
        rheo_effect::Intent::Compact => rheo_simplify::AskIntent::Compact,
        rheo_effect::Intent::AuditLogic => rheo_simplify::AskIntent::AuditLogic,
        _ => rheo_simplify::AskIntent::Query,
    };
    let prose_doc_path = document
        .as_ref()
        .map(|(path, _)| path.display().to_string())
        .or_else(|| match common.request.targets.first() {
            Some(rheo_effect::Target::Document(path)) => Some(path.display().to_string()),
            _ => None,
        });
    let req = rheo_simplify::SimplifyRequest {
        target,
        intent,
        prompt: &prompt,
        prompts: &common.prompts,
        positionals: &positionals,
        rest: &common.rest,
        lsp: common.lsp.as_deref(),
        json: common.json,
        timeout: common.timeout,
        prose_doc_path,
    };
    // S12: a recognised prompt-only inquiry is not a code-workspace query;
    // fall through to ask_one, which answers it through the inquiry route.
    // Only a prose-looking essence target bypasses the simplify executor:
    // `explain stats.go:top` is a code explanation (its named refusal) and
    // must not be diverted by the essence surface form.
    let essence_target =
        rheo_reason::inquiry::parse_essence_question(&prompt).is_some_and(|phrase| {
            let phrase = phrase.trim();
            matches!(phrase, "this" | "this file" | "this document" | "this doc")
                || phrase.ends_with(".md")
                || phrase.ends_with(".txt")
                || phrase.ends_with(".markdown")
                || Path::new(&phrase).is_file()
                || Path::new(&format!("{phrase}.md")).is_file()
                || Path::new(&format!("docs/{phrase}.md")).is_file()
        });
    if essence_target
        || rheo_reason::inquiry::parse_similarity_question(&prompt).is_some()
        || rheo_reason::inquiry::parse_choice_question(&prompt).is_some()
        || rheo_reason::inquiry::parse_circle_question(&prompt).is_some()
        || rheo_reason::inquiry::parse_river_question(&prompt).is_some()
    {
        return Ok(None);
    }
    rheo_simplify::execute(&req, &CliProseRunner, &CliEditApplier)
}

/// A project prompt with a repair keyword is a repair request, not a document
/// question. `ask` only classifies; `fix` is the single parser for repair
/// options and reproduction discovery.
/// `'crates/foo compact'` -> `["crates/foo", "compact"]` when the head names
/// an existing file or directory. A prompt with no target is unchanged.
fn leading_target_positionals(positionals: &[String]) -> Vec<String> {
    let [only] = positionals else {
        return positionals.to_vec();
    };
    let Some((head, tail)) = only.split_once(char::is_whitespace) else {
        return positionals.to_vec();
    };
    let path = std::path::Path::new(head);
    if (path.is_file() || path.is_dir()) && !tail.trim().is_empty() {
        vec![head.to_string(), tail.trim().to_string()]
    } else {
        positionals.to_vec()
    }
}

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
        return Err("join needs extracted text; run `rheo pdf` first or pass the .txt".to_string());
    }
    let (report, _text, _source) = rheo_simplify::join::join_files(
        std::path::Path::new(&options.document),
        std::path::Path::new(constants),
        std::path::Path::new(map),
    )?;
    if options.json {
        let value = report.to_json(&options.document, constants, map);
        crate::json_out::print(value, envelope_target(options))?;
    } else {
        print!("{}", report.format_text(&options.document, constants));
    }
    Ok(report.exit_code())
}

fn envelope_target(options: &Options) -> &Path {
    if options.document.is_empty() {
        Path::new(".")
    } else {
        Path::new(&options.document)
    }
}

fn abductive_probe_json(probe: &rheo_reason::abduction::AbductiveProbe) -> plugin_api::Json {
    plugin_api::Json::object(vec![
        ("id", plugin_api::Json::string(probe.id.clone())),
        ("query", plugin_api::Json::string(probe.query.clone())),
        ("gap", plugin_api::Json::string(probe.gap.clone())),
        ("kind", plugin_api::Json::string(probe.kind.label())),
        (
            "missing",
            plugin_api::Json::array(
                probe
                    .missing
                    .iter()
                    .map(|item| plugin_api::Json::string(item.clone()))
                    .collect(),
            ),
        ),
        (
            "property",
            probe
                .property
                .clone()
                .map(plugin_api::Json::string)
                .unwrap_or(plugin_api::Json::Null),
        ),
        ("tier", plugin_api::Json::string(probe.tier.label())),
        ("witness", plugin_api::Json::string(probe.witness.clone())),
    ])
}

fn abductive_probes_json(probes: &[rheo_reason::abduction::AbductiveProbe]) -> plugin_api::Json {
    plugin_api::Json::array(probes.iter().map(abductive_probe_json).collect())
}

fn print_abductive_probes(probes: &[rheo_reason::abduction::AbductiveProbe]) {
    for probe in probes {
        let detail = probe
            .property
            .as_deref()
            .map(str::to_string)
            .unwrap_or_else(|| probe.missing.join(", "));
        println!(
            "probe: {} · {} · hypothetical{}",
            probe.kind.label(),
            probe.gap,
            if detail.is_empty() {
                String::new()
            } else {
                format!(" · {detail}")
            }
        );
    }
}

fn emit_propositional_answer(options: &Options, text: &str, statement: &str) -> u8 {
    if rheo_reason::first_order::looks_first_order(text, statement) {
        return emit_first_order_answer(options, text, statement);
    }
    match rheo_reason::propositional::evaluate_document(text, statement) {
        Ok(outcome) => {
            let label = outcome.truth.label();
            let explanation = match outcome.truth {
                rheo_reason::propositional::Truth::True => "the premises entail the statement",
                rheo_reason::propositional::Truth::False => {
                    "the premises entail the negation of the statement"
                }
                rheo_reason::propositional::Truth::Uncertain => {
                    "the premises entail neither the statement nor its negation"
                }
            };
            let mut lines: Vec<usize> = outcome.premises.clone();
            lines.sort_unstable();
            lines.dedup();
            let spans: Vec<String> = lines.iter().map(|line| format!("p{line}")).collect();
            if options.json {
                let row = plugin_api::Json::object(vec![
                    ("label", plugin_api::Json::string("answer")),
                    ("detail", plugin_api::Json::string(label)),
                    ("answer", plugin_api::Json::string(label)),
                    (
                        "basis",
                        plugin_api::Json::string("propositional_entailment"),
                    ),
                    ("explanation", plugin_api::Json::string(explanation)),
                    ("atoms", plugin_api::Json::number(outcome.atoms)),
                    (
                        "spans",
                        plugin_api::Json::array(
                            spans
                                .iter()
                                .map(|span| plugin_api::Json::string(span.clone()))
                                .collect(),
                        ),
                    ),
                    ("abductive_probes", abductive_probes_json(&outcome.probes)),
                ]);
                let envelope = rheo_effect::Envelope::rows(
                    Some(options.document.clone()),
                    rheo_effect::Basis::Explicit {
                        target: options.document.clone(),
                    },
                    vec![row],
                );
                emit_envelope(&envelope, options);
            } else {
                println!("answer: {label}");
                println!(
                    "basis: propositional entailment over {} atom(s); {explanation}",
                    outcome.atoms
                );
                if !spans.is_empty() {
                    println!("spans: {}", spans.join(", "));
                }
                print_abductive_probes(&outcome.probes);
            }
            0
        }
        Err(error) => {
            let reason = format!("propositional fragment: {error}");
            if options.json {
                let envelope = rheo_effect::Envelope::refused(
                    Some(options.document.clone()),
                    rheo_effect::Basis::Explicit {
                        target: options.document.clone(),
                    },
                    "propositional_out_of_fragment",
                    &reason,
                    rheo_effect::Next::question(
                        "Restate each premise without quantifiers or idioms outside propositional frames",
                    ),
                );
                emit_envelope(&envelope, options);
            } else {
                println!("unknown: {reason}");
            }
            1
        }
    }
}

fn emit_first_order_answer(options: &Options, text: &str, statement: &str) -> u8 {
    match rheo_reason::first_order::evaluate_document(text, statement) {
        Ok(outcome) => {
            let label = outcome.truth.label();
            let explanation = match outcome.truth {
                rheo_reason::propositional::Truth::True => "the premises entail the statement",
                rheo_reason::propositional::Truth::False => {
                    "the premises entail the negation of the statement"
                }
                rheo_reason::propositional::Truth::Uncertain => {
                    "the premises entail neither the statement nor its negation; models exist for both sides"
                }
            };
            let mut lines: Vec<usize> = outcome.premises.clone();
            lines.sort_unstable();
            lines.dedup();
            let spans: Vec<String> = lines.iter().map(|line| format!("p{line}")).collect();
            if options.json {
                let row = plugin_api::Json::object(vec![
                    ("label", plugin_api::Json::string("answer")),
                    ("detail", plugin_api::Json::string(label)),
                    ("answer", plugin_api::Json::string(label)),
                    ("basis", plugin_api::Json::string("first_order_tableau")),
                    ("explanation", plugin_api::Json::string(explanation)),
                    ("proof_kind", plugin_api::Json::string(outcome.proof_kind)),
                    ("predicates", plugin_api::Json::number(outcome.predicates)),
                    ("terms", plugin_api::Json::number(outcome.terms)),
                    ("steps", plugin_api::Json::number(outcome.steps)),
                    ("branches", plugin_api::Json::number(outcome.branches)),
                    ("readings", plugin_api::Json::number(outcome.readings)),
                    (
                        "model_terms",
                        plugin_api::Json::array(
                            outcome
                                .model_terms
                                .iter()
                                .map(|count| plugin_api::Json::number(*count))
                                .collect(),
                        ),
                    ),
                    (
                        "spans",
                        plugin_api::Json::array(
                            spans
                                .iter()
                                .map(|span| plugin_api::Json::string(span.clone()))
                                .collect(),
                        ),
                    ),
                    (
                        "frames",
                        plugin_api::Json::array(
                            outcome
                                .frames
                                .iter()
                                .map(|frame| {
                                    plugin_api::Json::object(vec![
                                        ("key", plugin_api::Json::string(frame.key.clone())),
                                        (
                                            "words",
                                            plugin_api::Json::array(
                                                frame
                                                    .words
                                                    .iter()
                                                    .map(|word| {
                                                        plugin_api::Json::string(word.clone())
                                                    })
                                                    .collect(),
                                            ),
                                        ),
                                        ("arity", plugin_api::Json::number(frame.arity)),
                                        (
                                            "roles",
                                            plugin_api::Json::array(
                                                frame
                                                    .roles
                                                    .iter()
                                                    .map(|role| {
                                                        plugin_api::Json::string(role.code())
                                                    })
                                                    .collect(),
                                            ),
                                        ),
                                        (
                                            "directions",
                                            plugin_api::Json::array(
                                                frame
                                                    .directions
                                                    .iter()
                                                    .map(|direction| {
                                                        plugin_api::Json::string(direction.code())
                                                    })
                                                    .collect(),
                                            ),
                                        ),
                                        (
                                            "guards",
                                            plugin_api::Json::array(
                                                frame
                                                    .guards
                                                    .iter()
                                                    .map(|guard| {
                                                        plugin_api::Json::string(guard.clone())
                                                    })
                                                    .collect(),
                                            ),
                                        ),
                                        (
                                            "rules",
                                            plugin_api::Json::array(
                                                frame
                                                    .rules
                                                    .iter()
                                                    .map(|rule| {
                                                        plugin_api::Json::string(rule.clone())
                                                    })
                                                    .collect(),
                                            ),
                                        ),
                                        (
                                            "spans",
                                            plugin_api::Json::array(
                                                frame
                                                    .spans
                                                    .iter()
                                                    .map(|span| {
                                                        plugin_api::Json::string(span.clone())
                                                    })
                                                    .collect(),
                                            ),
                                        ),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                    (
                        "reading_provenance",
                        plugin_api::Json::array(
                            outcome
                                .reading_provenance
                                .iter()
                                .map(|trace| {
                                    plugin_api::Json::object(vec![
                                        ("span", plugin_api::Json::string(trace.span.clone())),
                                        (
                                            "line",
                                            trace.line.map_or(
                                                plugin_api::Json::Null,
                                                plugin_api::Json::number,
                                            ),
                                        ),
                                        (
                                            "rules",
                                            plugin_api::Json::array(
                                                trace
                                                    .rules
                                                    .iter()
                                                    .map(|rule| {
                                                        plugin_api::Json::string(rule.clone())
                                                    })
                                                    .collect(),
                                            ),
                                        ),
                                        (
                                            "frames",
                                            plugin_api::Json::array(
                                                trace
                                                    .frames
                                                    .iter()
                                                    .map(|frame| {
                                                        plugin_api::Json::string(frame.clone())
                                                    })
                                                    .collect(),
                                            ),
                                        ),
                                        (
                                            "guards",
                                            plugin_api::Json::array(
                                                trace
                                                    .guards
                                                    .iter()
                                                    .map(|guard| {
                                                        plugin_api::Json::string(guard.clone())
                                                    })
                                                    .collect(),
                                            ),
                                        ),
                                        (
                                            "atoms",
                                            plugin_api::Json::array(
                                                trace
                                                    .atoms
                                                    .iter()
                                                    .map(|atom| {
                                                        plugin_api::Json::string(atom.clone())
                                                    })
                                                    .collect(),
                                            ),
                                        ),
                                        (
                                            "ambiguity",
                                            trace.ambiguity.clone().map_or(
                                                plugin_api::Json::Null,
                                                plugin_api::Json::string,
                                            ),
                                        ),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                    (
                        "hypothetical_assumptions",
                        plugin_api::Json::array(
                            outcome
                                .hypothetical_assumptions
                                .iter()
                                .map(|assumption| plugin_api::Json::string(assumption.clone()))
                                .collect(),
                        ),
                    ),
                    (
                        "reading_digest",
                        plugin_api::Json::string(outcome.reading_digest.clone()),
                    ),
                    (
                        "active_rules",
                        plugin_api::Json::array(
                            outcome
                                .active_rules
                                .iter()
                                .map(|rule| plugin_api::Json::string(rule.clone()))
                                .collect(),
                        ),
                    ),
                    (
                        "missing_links",
                        plugin_api::Json::array(
                            outcome
                                .missing_links
                                .iter()
                                .map(|link| {
                                    plugin_api::Json::object(vec![
                                        ("kind", plugin_api::Json::string(link.kind.code())),
                                        ("detail", plugin_api::Json::string(link.detail.clone())),
                                        (
                                            "frames",
                                            plugin_api::Json::array(
                                                link.frame_keys
                                                    .iter()
                                                    .map(|key| {
                                                        plugin_api::Json::string(key.clone())
                                                    })
                                                    .collect(),
                                            ),
                                        ),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                    (
                        "active_rules",
                        plugin_api::Json::array(
                            outcome
                                .active_rules
                                .iter()
                                .map(|rule| plugin_api::Json::string(rule.clone()))
                                .collect(),
                        ),
                    ),
                    (
                        "abductive_probes",
                        abductive_probes_json(&outcome.probes.probes),
                    ),
                ]);
                let envelope = rheo_effect::Envelope::rows(
                    Some(options.document.clone()),
                    rheo_effect::Basis::Explicit {
                        target: options.document.clone(),
                    },
                    vec![row],
                );
                emit_envelope(&envelope, options);
            } else {
                println!("answer: {label}");
                println!(
                    "basis: first-order {} over {} predicate(s), {} constant(s); {explanation}",
                    outcome.proof_kind, outcome.predicates, outcome.terms
                );
                if outcome.proof_kind == "model-pair" {
                    println!(
                        "models: both sides satisfiable with {} and {} term(s)",
                        outcome.model_terms.first().copied().unwrap_or(0),
                        outcome.model_terms.get(1).copied().unwrap_or(0)
                    );
                }
                if outcome.readings > 1 {
                    println!("readings: {} agreeing reading(s)", outcome.readings);
                }
                for link in &outcome.missing_links {
                    println!("missing: {}", link.detail);
                }
                print_abductive_probes(&outcome.probes.probes);
                if !spans.is_empty() {
                    println!("spans: {}", spans.join(", "));
                }
            }
            0
        }
        Err(error) => {
            let reason = format!("first-order: {error}");
            if options.json {
                let envelope = rheo_effect::Envelope::refused(
                    Some(options.document.clone()),
                    rheo_effect::Basis::Explicit {
                        target: options.document.clone(),
                    },
                    error.kind.code(),
                    &reason,
                    rheo_effect::Next::question(
                        "Use explicit quantifiers, simple copular predicates, or list the missing form",
                    ),
                );
                emit_envelope(&envelope, options);
            } else {
                println!("unknown: {reason}");
            }
            1
        }
    }
}

fn emit_envelope(envelope: &rheo_effect::Envelope, options: &Options) {
    let refused = envelope.status() != rheo_effect::Status::Ok;
    let refusal = refused.then_some(envelope.reason_code.as_str());
    let observed = should_observe_inline_ledger()
        .then(|| observe_options_prompt(options, refusal))
        .flatten();
    if let Some((participation, _)) = &observed {
        let status = match envelope.status() {
            rheo_effect::Status::Ok => "verified",
            rheo_effect::Status::Unknown => "unknown",
            rheo_effect::Status::Refused => {
                if envelope.reason_code.contains("contradict") {
                    "contradiction"
                } else {
                    "refused"
                }
            }
        };
        let witness = format!(
            "envelope:{:016x}",
            rheo_effect::document_hash(&envelope.render())
        );
        record_answer_outcome(options, participation, status, &witness);
    }
    let participation = if refused {
        observed.as_ref().map(|(participation, event)| {
            rheo_host::ledger::participation_json(participation, event.as_deref(), refusal)
        })
    } else {
        None
    };
    crate::json_out::print_envelope_with_participation(
        envelope,
        envelope_target(options),
        options.model_id.as_deref(),
        participation,
    );
}

/// Record the one answer outcome in the shared movement ledger. The query
/// participation event is separate; this carries the act status, active forms
/// and witness so later movement reports and feedback share the same ledger.
/// Avoid blocking read-only `ask` answers on full-file SHA-256 verification
/// and atomic rewrites of a large `learning-ledger.rheom` (> 1 MiB) unless
/// explicitly opted in via `RHEO_OBSERVE_LEDGER=1`. Small ledgers (such as
/// fresh test fixtures) still record inline as before.
fn should_observe_inline_ledger() -> bool {
    const MAX_INLINE_LEDGER_BYTES: u64 = 1024 * 1024;
    if std::env::var_os("RHEO_OBSERVE_LEDGER").is_some() {
        return true;
    }
    let Ok(dir) = rheo_host::model::model_dir(None) else {
        return true;
    };
    let path = rheo_host::ledger::ledger_path(&dir);
    match fs::metadata(&path) {
        Ok(meta) => meta.len() <= MAX_INLINE_LEDGER_BYTES,
        Err(_) => true,
    }
}

fn record_answer_outcome(
    options: &Options,
    participation: &rheo_reason::form_spec::FormParticipation,
    status: &str,
    witness: &str,
) {
    let draft =
        rheo_host::outcome::OutcomeDraft::new("answer", options.question(), status, witness)
            .with_participation(participation);
    if let Ok(dir) = rheo_host::model::model_dir(None) {
        let _ = rheo_host::outcome::record_outcome(Some(&dir), draft);
    }
}

/// Derive the observer participation for the current question and append one
/// idempotent query event when a model ledger is present.
fn observe_options_prompt(
    options: &Options,
    refusal: Option<&str>,
) -> Option<(rheo_reason::form_spec::FormParticipation, Option<String>)> {
    let prompt = options.question().trim();
    if prompt.is_empty() {
        return None;
    }
    let learned = crate::library::learned_context();
    if let Ok(dir) = rheo_host::model::model_dir(None)
        && rheo_host::ledger::ledger_path(&dir).exists()
    {
        return rheo_host::ledger::observe_prompt_participation(
            &dir,
            prompt,
            &learned,
            refusal.map(str::to_string),
        )
        .ok();
    }
    let catalog = rheo_reason::form_spec::FormCatalog::from_context(&learned);
    Some((catalog.participation_from_prompt(prompt), None))
}

/// S11 first slice: a similarity question over admitted kinds. The facts
/// come from the lexicon's hypernym edges (cited by synset offset); the
/// engine decides shared kind vs presupposition disconnect. No entity is
/// named here — the terms are the question's, the kinds are the lexicon's.
fn answer_similarity(options: &Options, left: &str, right: &str) -> u8 {
    use rheo_reason::inquiry::{KindFact, Similarity};
    let Some((wordnet_dir, _)) = find_lexicons() else {
        let explain = format!(
            "No lexicon is available, so no admitted kind for {left} or {right} can be demonstrated."
        );
        if options.json {
            let envelope = rheo_effect::Envelope::refused(
                None,
                rheo_effect::Basis::None,
                "unbound_term",
                &explain,
                rheo_effect::Next::command("Set RHEO_LEXICONS to the lexicon directory"),
            );
            emit_envelope(&envelope, options);
        } else {
            println!("{explain}");
        }
        return 1;
    };
    let mut facts: Vec<KindFact> = rheo_read::wordnet::WordNet::noun_kind_facts(
        &wordnet_dir,
        &[left.to_string(), right.to_string()],
    )
    .unwrap_or_default()
    .into_iter()
    .map(|(term, kind, span)| KindFact::new(term, kind, span))
    .collect();
    // Clarification re-entry: declarative kind assertions in the prompt
    // itself ("A quokka is an animal. Why is a raven like a quokka?") are
    // cited session facts beside the lexicon's, never upgrades of it.
    let prompt = options.question();
    for assertion in rheo_reason::inquiry::parse_kind_assertions(prompt) {
        if assertion.term == left || assertion.term == right {
            facts.push(assertion);
        }
    }
    let outcome = rheo_reason::inquiry::common_kinds(left, right, &facts, 6);
    let explained = outcome.explain();
    match outcome {
        Similarity::Shared { spans, .. } => {
            let explain = explained;
            if options.json {
                let row = plugin_api::Json::object(vec![
                    ("label", plugin_api::Json::string("answer")),
                    ("detail", plugin_api::Json::string(explain)),
                    (
                        "spans",
                        plugin_api::Json::array(
                            spans
                                .iter()
                                .map(|span| plugin_api::Json::string(span.clone()))
                                .collect(),
                        ),
                    ),
                ]);
                let envelope =
                    rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, vec![row]);
                emit_envelope(&envelope, options);
            } else {
                println!("{explain}");
                if !spans.is_empty() {
                    println!("spans: {}", spans.join(", "));
                }
            }
            0
        }
        Similarity::Disconnected(disconnect) => {
            let explain = disconnect.explain();
            let (code, next) = match &disconnect {
                rheo_reason::inquiry::Disconnect::Presupposition { .. } => (
                    "presupposition",
                    rheo_effect::Next::question(
                        "State the intended shared property, or the sense in which the two are alike",
                    ),
                ),
                rheo_reason::inquiry::Disconnect::UnboundTerm { term } => (
                    "unbound_term",
                    rheo_effect::Next::question(format!("Supply an admitted kind for {term}")),
                ),
                other => (
                    other.kind(),
                    rheo_effect::Next::question("Rephrase the question or add a source"),
                ),
            };
            if options.json {
                let envelope = rheo_effect::Envelope::refused(
                    None,
                    rheo_effect::Basis::None,
                    code,
                    &explain,
                    next,
                );
                emit_envelope(&envelope, options);
            } else {
                println!("{explain}");
                if let rheo_reason::inquiry::Disconnect::Presupposition {
                    left_kinds,
                    right_kinds,
                    spans,
                    ..
                } = &disconnect
                {
                    println!(
                        "kinds admitted: {left} ({left_kinds}); {right} ({right_kinds})",
                        left_kinds = left_kinds.join(", "),
                        right_kinds = right_kinds.join(", "),
                    );
                    if !spans.is_empty() {
                        println!("spans: {}", spans.join(", "));
                    }
                }
            }
            1
        }
    }
}

/// S11 speech attribution: `Alice said …` binds a `says` fact without
/// asserting it; `Who said …?` answers the speaker, `Is …?` disconnects as
/// attributed-only unless the prompt also asserts the proposition.
fn answer_attribution(
    options: &Options,
    question: &rheo_reason::inquiry::AttributionQuestion,
) -> u8 {
    use rheo_reason::inquiry::{Attribution, attribution_answer};
    let prompt = options.question();
    let attributed = rheo_reason::inquiry::parse_speech_attributions(prompt);
    let asserted = rheo_reason::inquiry::parse_asserted_propositions(prompt);
    let outcome = attribution_answer(question, &attributed, &asserted);
    let explained = outcome.explain();
    match outcome {
        Attribution::Said { spans, .. } | Attribution::Asserted { spans, .. } => {
            if options.json {
                let mut fields = vec![
                    ("label", plugin_api::Json::string("answer")),
                    ("detail", plugin_api::Json::string(explained)),
                ];
                if !spans.is_empty() {
                    fields.push((
                        "spans",
                        plugin_api::Json::array(
                            spans
                                .iter()
                                .map(|span| plugin_api::Json::string(span.clone()))
                                .collect(),
                        ),
                    ));
                }
                let row = plugin_api::Json::object(fields);
                let envelope =
                    rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, vec![row]);
                emit_envelope(&envelope, options);
            } else {
                println!("{explained}");
                if !spans.is_empty() {
                    println!("spans: {}", spans.join(", "));
                }
            }
            0
        }
        Attribution::Disconnected(disconnect) => {
            let next_text = match rheo_reason::inquiry::next_for(&disconnect) {
                rheo_reason::inquiry::NextStep::Question(text)
                | rheo_reason::inquiry::NextStep::Lookup(text)
                | rheo_reason::inquiry::NextStep::Probe(text) => text,
            };
            if options.json {
                let envelope = rheo_effect::Envelope::refused(
                    None,
                    rheo_effect::Basis::None,
                    disconnect.kind(),
                    &explained,
                    rheo_effect::Next::question(next_text),
                );
                emit_envelope(&envelope, options);
            } else {
                println!("{explained}");
                println!("next: {next_text}");
            }
            1
        }
    }
}

/// Resolve an essence phrase to a document: `this file` is the explicit
/// source, a stem matches the explicit source or a candidate path
/// (`X`, `X.md`, `docs/X`, `docs/X.md`, `docs/X.txt`), and the global
/// library resolves only on a stem match — a guessed book is never an
/// essence target by vibe.
fn resolve_essence_document(options: &Options, raw_phrase: &str) -> Option<PathBuf> {
    let phrase = raw_phrase
        .trim()
        .trim_end_matches(['.', '?', '!'])
        .trim()
        .to_lowercase();
    let stemmed = phrase.strip_prefix("the ").unwrap_or(&phrase).trim();
    if matches!(
        stemmed,
        "" | "this" | "it" | "this file" | "this document" | "this doc"
    ) {
        let path = PathBuf::from(&options.document);
        return path.is_file().then_some(path);
    }
    let needle = Path::new(stemmed)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(stemmed)
        .to_lowercase();
    let explicit = PathBuf::from(&options.document);
    if explicit.is_file()
        && explicit
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| stem.eq_ignore_ascii_case(&needle))
    {
        return Some(explicit);
    }
    for candidate in [
        stemmed.to_string(),
        format!("{stemmed}.md"),
        format!("docs/{stemmed}"),
        format!("docs/{stemmed}.md"),
        format!("docs/{stemmed}.txt"),
    ] {
        let path = PathBuf::from(&candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    // A file is already the scope — named by the caller, or guessed from
    // the library for a prompt-only ask (whose stem the check above already
    // tested) — so a phrase naming some other library document does not
    // hijack the ask. The fallback below also syncs the whole library
    // ledger, which every `what is X` concept question would otherwise pay
    // (twice, elapsed, on the prompt-only route) before reaching the reader.
    if explicit.is_file() {
        return None;
    }
    if let Ok(outcome) = rheo_library::resolve_question(stemmed, 3)
        && outcome.winner_path.is_file()
        && Path::new(&outcome.winner_relpath)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| stem.eq_ignore_ascii_case(&needle))
    {
        return Some(outcome.winner_path);
    }
    None
}

/// The essence route: the most condensed faithful form of a document —
/// its definitional lead and normative core, in the source's own sentences
/// (see `rheo_read::ops::essence_sentences`). Falls through (`None`) when
/// the phrase names no document, so code explanations and concept
/// questions keep their existing routes.
fn answer_essence(options: &Options, phrase: &str) -> Option<u8> {
    let path = resolve_essence_document(options, phrase)?;
    let text = fs::read_to_string(&path).ok()?;
    if text.contains('\0') {
        return None;
    }
    let label = path.display().to_string();
    let (detail, spans, kept, total) = match find_lexicons() {
        Some((wordnet_dir, _)) => {
            let wordnet = rheo_read::wordnet::WordNet::load_cached(
                &wordnet_dir,
                Some(&rheo_read::wordnet::shared_cache_dir()),
            )
            .ok()?;
            let report = rheo_read::ops::compact_prose(
                &text,
                &wordnet,
                None,
                rheo_read::ops::CompactOptions::default(),
            )
            .ok()?;
            let selected = rheo_read::ops::essence_sentences(&report);
            if selected.is_empty() {
                let explain = format!(
                    "No admitted essence can be demonstrated for {label}: the document yields no essential definitional sentences."
                );
                if options.json {
                    let envelope = rheo_effect::Envelope::refused(
                        None,
                        rheo_effect::Basis::None,
                        "generation_gap",
                        &explain,
                        rheo_effect::Next::question("Ask about a specific claim in the document"),
                    );
                    emit_envelope(&envelope, options);
                } else {
                    println!("{explain}");
                }
                return Some(1);
            }
            let detail = selected
                .iter()
                .map(|s| s.sentence.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let mut spans: Vec<String> = selected
                .iter()
                .map(|s| format!("{}:{}", s.page, s.line))
                .collect();
            spans.dedup();
            (detail, spans, selected.len(), report.total_sentences)
        }
        None => {
            // No lexicon, no ledger: the lead paragraphs are the honest
            // residue — headings and tables skipped, budget-capped.
            let mut detail = String::new();
            for paragraph in text.split("\n\n") {
                let paragraph = paragraph.trim();
                if paragraph.is_empty()
                    || paragraph.starts_with('#')
                    || paragraph.starts_with('|')
                    || paragraph.starts_with('>')
                {
                    continue;
                }
                let flat = paragraph.split_whitespace().collect::<Vec<_>>().join(" ");
                if detail.len() + flat.len() > 1_200 && !detail.is_empty() {
                    break;
                }
                if !detail.is_empty() {
                    detail.push(' ');
                }
                detail.push_str(&flat);
            }
            if detail.is_empty() {
                return None;
            }
            (detail, Vec::new(), 0, 0)
        }
    };
    if options.json {
        let mut fields = vec![
            ("label", plugin_api::Json::string("answer")),
            ("detail", plugin_api::Json::string(detail)),
        ];
        if !spans.is_empty() {
            fields.push((
                "spans",
                plugin_api::Json::array(
                    spans
                        .iter()
                        .map(|span| plugin_api::Json::string(span.clone()))
                        .collect(),
                ),
            ));
        }
        let row = plugin_api::Json::object(fields);
        let envelope = rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, vec![row]);
        emit_envelope(&envelope, options);
    } else {
        println!("{detail}");
        if total > 0 {
            println!("basis: essence of {label} ({kept} of {total} sentences kept, condensed)");
        } else {
            println!("basis: essence of {label} (lead paragraphs; no lexicon available)");
        }
        if !spans.is_empty() {
            println!(
                "spans: {}",
                spans
                    .iter()
                    .take(12)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    Some(0)
}

pub(crate) fn find_pack_file(name: &str) -> Option<std::path::PathBuf> {
    rheo_host::paths::find_pack_file(name)
}

/// S11 choice inquiries against a versioned pack file. The pack is data;
/// this route only binds the question's goal phrase and options against it.
/// Returns None (fall through) when the pack binds neither the goal nor any
/// option, so unrelated prompts still reach the library.
fn answer_choice(options: &Options, question: &rheo_reason::inquiry::ChoiceQuestion) -> Option<u8> {
    answer_choice_at(question, options.json, envelope_target(options))
}

/// Prompt-only choice inquiries (`I want to wash my car... Should I walk or
/// drive?`) are answered before any document/library resolution, through the
/// same motion pack and projection as `answer_choice`.
pub(crate) fn answer_choice_prompt(text: &str, json: bool) -> Option<u8> {
    let question = rheo_reason::inquiry::parse_choice_question(text)?;
    answer_choice_at(&question, json, Path::new("."))
}

fn answer_choice_at(
    question: &rheo_reason::inquiry::ChoiceQuestion,
    json: bool,
    target: &Path,
) -> Option<u8> {
    use rheo_reason::inquiry::{ChoiceOutcome, Disconnect};
    let pack_path = find_pack_file("motion.rhl")?;
    let text = std::fs::read_to_string(&pack_path).ok()?;
    let pack = rheo_reason::domain_pack::DomainPack::parse(&text).ok()?;
    let goal_bound = pack.resolve_symbol(&question.goal_phrase).is_some()
        || pack.resolve(&question.goal_phrase).is_some();
    let option_bound = question
        .options
        .iter()
        .any(|option| pack.derives("action", &[option]));
    if !goal_bound && !option_bound {
        return None;
    }
    let outcome = rheo_reason::inquiry::admissible_choice(question, &pack);
    let explain = outcome.explain();
    match outcome {
        ChoiceOutcome::Admissible { .. } => {
            if json {
                let row = plugin_api::Json::object(vec![
                    ("label", plugin_api::Json::string("answer")),
                    ("detail", plugin_api::Json::string(explain)),
                    (
                        "pack",
                        plugin_api::Json::string(format!("{}@{:016x}", pack.name, pack.hash)),
                    ),
                ]);
                let envelope =
                    rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, vec![row]);
                crate::json_out::print_envelope(&envelope, target);
            } else {
                println!("{explain}");
                println!("basis: pack {}@{:016x}", pack.name, pack.hash);
            }
            Some(0)
        }
        ChoiceOutcome::Disconnected(disconnect) => {
            let next = match &disconnect {
                Disconnect::MissingPremise { atom } => {
                    rheo_effect::Next::question(format!("Supply the missing premise: {atom}"))
                }
                Disconnect::UnboundTerm { term } => {
                    rheo_effect::Next::question(format!("Supply an admitted goal for {term}"))
                }
                Disconnect::Divergence { .. } => rheo_effect::Next::question(
                    "State the criterion that chooses among the admissible actions",
                ),
                other => rheo_effect::Next::question(other.explain()),
            };
            if json {
                let envelope = rheo_effect::Envelope::refused(
                    None,
                    rheo_effect::Basis::None,
                    disconnect.kind(),
                    &explain,
                    next,
                );
                crate::json_out::print_envelope(&envelope, target);
            } else {
                println!("{explain}");
            }
            Some(1)
        }
    }
}

/// S11 spatial inquiries: a bound circle question decided by the
/// orientation pack's assignment projection.
fn answer_circle(options: &Options, bound: &rheo_reason::inquiry::CircleQuestion) -> Option<u8> {
    let pack_path = find_pack_file("orientation.rhl")?;
    let text = std::fs::read_to_string(&pack_path).ok()?;
    let pack = rheo_reason::domain_pack::DomainPack::parse(&text).ok()?;
    let query = format!("{}(?x, {})", bound.query_pred, bound.query_entity);
    let side = if bound.query_pred.contains("right") {
        "right"
    } else {
        "left"
    };
    let capitalise = |name: &str| -> String {
        let mut chars = name.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => name.to_string(),
        }
    };
    let entity = capitalise(&bound.query_entity);
    match rheo_reason::inquiry::projected_answers(&bound.problem, &pack, &query) {
        Ok(answers) if answers.len() == 1 => {
            let answer = answers.iter().next().expect("one");
            let detail = format!("{} is on {entity}'s immediate {side}.", capitalise(answer));
            if options.json {
                let row = plugin_api::Json::object(vec![
                    ("label", plugin_api::Json::string("answer")),
                    ("detail", plugin_api::Json::string(detail)),
                    (
                        "pack",
                        plugin_api::Json::string(format!("{}@{:016x}", pack.name, pack.hash)),
                    ),
                ]);
                let envelope =
                    rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, vec![row]);
                emit_envelope(&envelope, options);
            } else {
                println!("{detail}");
                println!("basis: pack {}@{:016x}", pack.name, pack.hash);
            }
            Some(0)
        }
        Ok(answers) if !answers.is_empty() => {
            let detail = format!(
                "{entity}'s immediate {side} could be any of: {} (the premises do not determine one).",
                answers.iter().cloned().collect::<Vec<_>>().join(", ")
            );
            if options.json {
                let row = plugin_api::Json::object(vec![
                    ("label", plugin_api::Json::string("answer")),
                    ("detail", plugin_api::Json::string(detail)),
                ]);
                let envelope =
                    rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, vec![row]);
                emit_envelope(&envelope, options);
            } else {
                println!("{detail}");
            }
            Some(0)
        }
        Ok(_) => {
            println!("No surviving assignment answers the question.");
            Some(1)
        }
        Err(disconnect) => {
            let explain = disconnect.explain();
            if options.json {
                let envelope = rheo_effect::Envelope::refused(
                    None,
                    rheo_effect::Basis::None,
                    disconnect.kind(),
                    &explain,
                    rheo_effect::Next::question("Rephrase the question or add a premise"),
                );
                emit_envelope(&envelope, options);
            } else {
                println!("{explain}");
            }
            Some(1)
        }
    }
}

/// S11 river inquiries: the binder selects the pack variant, the planner
/// owns the crossing. Step text is rendered from pack action names only.
fn answer_river(options: &Options, bound: &rheo_reason::inquiry::RiverQuestion) -> Option<u8> {
    let file = if bound.compartments {
        "river-compartments.rhl"
    } else {
        "river.rhl"
    };
    let path = find_pack_file(file)?;
    let text = std::fs::read_to_string(&path).ok()?;
    let program = rheo_reason::parse_program(&text).ok()?;
    let knowledge = rheo_reason::evaluate(&program).ok()?;
    let catalog = rheo_reason::plan::Catalog::from_knowledge(&knowledge).ok()?;
    let render_step = |action: &str| -> String {
        let mut parts = action.splitn(3, '_');
        let _cross = parts.next().unwrap_or("");
        let direction = parts.next().unwrap_or("");
        let item = parts.next().unwrap_or("");
        match (direction, item) {
            ("east", "alone") => "Cross alone to the far shore".into(),
            ("west", "alone") => "Return alone".into(),
            ("east", "all") => {
                "Cross in one trip with the wolf, the goat and the cabbage aboard, each in a separate compartment, so the wolf is never left alone with the goat nor the goat with the cabbage".into()
            }
            ("west", "all") => {
                "Return in one trip with the wolf, the goat and the cabbage aboard, each in a separate compartment".into()
            }
            ("east", item) => format!("Take the {item} across"),
            ("west", item) => format!("Bring the {item} back"),
            _ => action.to_string(),
        }
    };
    match catalog.optimal_plans("target", 12, rheo_reason::plan::PlanObjective::Steps) {
        Ok(plans) => {
            let plan = plans.into_iter().next().expect("one optimal plan");
            let steps: Vec<String> = plan.steps.iter().map(|s| render_step(&s.action)).collect();
            if options.json {
                let row = plugin_api::Json::object(vec![
                    ("label", plugin_api::Json::string("answer")),
                    ("detail", plugin_api::Json::string(steps.join("; "))),
                    ("pack", plugin_api::Json::string(file)),
                ]);
                let envelope =
                    rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, vec![row]);
                emit_envelope(&envelope, options);
            } else {
                for (index, step) in steps.iter().enumerate() {
                    println!("{}. {step}.", index + 1);
                }
                println!("basis: pack {file}");
            }
            Some(0)
        }
        Err(error) => {
            let explain = format!("No crossing plan within the bound: {error}");
            if options.json {
                let envelope = rheo_effect::Envelope::refused(
                    None,
                    rheo_effect::Basis::None,
                    "missing_premise",
                    &explain,
                    rheo_effect::Next::question("Rephrase the crossing or add a source"),
                );
                emit_envelope(&envelope, options);
            } else {
                println!("{explain}");
            }
            Some(1)
        }
    }
}

/// S12 tool choice: gloss-purpose affordances from the OEWN lexicon,
/// decided by the engine. Falls through (None) when no option is a known
/// noun, so unrelated prompts still reach the library.
fn answer_affordance(
    options: &Options,
    question: &rheo_reason::inquiry::ChoiceQuestion,
) -> Option<u8> {
    let (wordnet_dir, _) = find_lexicons()?;
    let oewn_dir = wordnet_dir
        .ancestors()
        .map(|ancestor| ancestor.join("oewn-2025"))
        .find(|candidate| candidate.is_dir())?;
    if !oewn_dir.is_dir() {
        return None;
    }
    let lexicon = rheo_read::oewn::Oewn::load(&oewn_dir).ok()?;
    if question
        .options
        .iter()
        .all(|option| !lexicon.has_noun(option))
    {
        return None;
    }
    let mut goal_words = question.goal_phrase.split_whitespace();
    let goal_verb = goal_words.next()?.to_string();
    let context: Vec<&str> = goal_words
        .filter(|w| {
            !matches!(
                *w,
                "a" | "an"
                    | "the"
                    | "into"
                    | "to"
                    | "for"
                    | "in"
                    | "on"
                    | "at"
                    | "of"
                    | "with"
                    | "and"
                    | "or"
            )
        })
        .collect();
    let affordances: Vec<rheo_reason::inquiry::Affordance> = question
        .options
        .iter()
        .filter_map(|option| {
            lexicon
                .best_with_context(option, &goal_verb, &context)
                .map(|capability| rheo_reason::inquiry::Affordance {
                    option: option.clone(),
                    verb: capability.verb,
                    distance: capability.distance,
                    context: capability.context,
                    span: capability.sense,
                })
        })
        .collect();
    let outcome =
        rheo_reason::inquiry::choose_by_affordance(&goal_verb, &question.options, &affordances);
    let explain = outcome.explain();
    match outcome {
        rheo_reason::inquiry::ChoiceOutcome::Admissible { action, .. } => {
            let spans: Vec<String> = affordances
                .iter()
                .filter(|a| a.option == action)
                .map(|a| a.span.clone())
                .collect();
            if options.json {
                let row = plugin_api::Json::object(vec![
                    ("label", plugin_api::Json::string("answer")),
                    ("detail", plugin_api::Json::string(explain)),
                    (
                        "spans",
                        plugin_api::Json::array(
                            spans
                                .iter()
                                .map(|s| plugin_api::Json::string(s.clone()))
                                .collect(),
                        ),
                    ),
                ]);
                let envelope =
                    rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, vec![row]);
                emit_envelope(&envelope, options);
            } else {
                println!("{explain}");
                if !spans.is_empty() {
                    println!("spans: {}", spans.join(", "));
                }
            }
            Some(0)
        }
        rheo_reason::inquiry::ChoiceOutcome::Disconnected(disconnect) => {
            let next = match rheo_reason::inquiry::next_for(&disconnect) {
                rheo_reason::inquiry::NextStep::Lookup(step) => rheo_effect::Next::question(step),
                rheo_reason::inquiry::NextStep::Probe(step) => rheo_effect::Next::command(step),
                rheo_reason::inquiry::NextStep::Question(step) => rheo_effect::Next::question(step),
            };
            if options.json {
                let envelope = rheo_effect::Envelope::refused(
                    None,
                    rheo_effect::Basis::None,
                    disconnect.kind(),
                    &explain,
                    next,
                );
                emit_envelope(&envelope, options);
            } else {
                println!("{explain}");
            }
            Some(1)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OrderCue {
    Common,
    Connect,
    Related,
    Differ,
}

struct OrderQuestion {
    cue: OrderCue,
    terms: Vec<String>,
}

fn order_alias(name: &str) -> String {
    name.trim()
        .trim_matches('`')
        .to_ascii_lowercase()
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn split_order_terms(body: &str) -> Vec<String> {
    let normalized = body
        .replace(" and ", ",")
        .replace(" & ", ",")
        .replace(" with ", ",")
        .replace(" vs ", ",")
        .replace(" versus ", ",");
    normalized
        .split(',')
        .map(|part| part.trim().trim_matches('`').trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

fn parse_order_question(question: &str) -> Option<OrderQuestion> {
    let lower = question
        .trim()
        .trim_end_matches(['?', '.', '!'])
        .trim()
        .to_ascii_lowercase();
    let patterns = [
        ("what do ", " have in common", OrderCue::Common),
        ("what do ", " share", OrderCue::Common),
        ("what connects ", "", OrderCue::Connect),
        ("what links ", "", OrderCue::Connect),
        ("what joins ", "", OrderCue::Connect),
        ("what form connects ", "", OrderCue::Connect),
        ("what form links ", "", OrderCue::Connect),
        ("what form joins ", "", OrderCue::Connect),
        ("what is the common form of ", "", OrderCue::Common),
        ("what is the common form between ", "", OrderCue::Common),
        ("what is the common form for ", "", OrderCue::Common),
        ("how are ", " connected", OrderCue::Related),
        ("how are ", " related", OrderCue::Related),
        ("how are ", " linked", OrderCue::Related),
        ("how do ", " differ", OrderCue::Differ),
        ("what differs between ", "", OrderCue::Differ),
    ];
    for (prefix, suffix, cue) in patterns {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let Some(body) = (if suffix.is_empty() {
                Some(rest)
            } else {
                rest.strip_suffix(suffix)
            }) else {
                continue;
            };
            let terms = split_order_terms(body);
            if !terms.is_empty() {
                return Some(OrderQuestion { cue, terms });
            }
        }
    }
    if lower.contains(" in common")
        || lower.contains(" share ")
        || lower.starts_with("what connects ")
        || lower.starts_with("what links ")
        || lower.starts_with("what joins ")
        || lower.contains(" connected")
        || lower.contains(" related")
        || lower.contains(" differ")
    {
        return Some(OrderQuestion {
            cue: OrderCue::Common,
            terms: Vec::new(),
        });
    }
    None
}

fn order_catalog() -> FormCatalog {
    rheo_host::form_model::load_snapshot(None)
        .map(|snapshot| snapshot.compiled.catalog)
        .unwrap_or_else(|_| FormCatalog::from_context(&crate::library::learned_context()))
}

fn resolve_order_term<'a>(catalog: &'a FormCatalog, term: &str) -> Option<&'a FormSpec> {
    let mut cleaned = term.trim().trim_matches('`').trim().to_ascii_lowercase();
    for prefix in ["the ", "a ", "an "] {
        if let Some(rest) = cleaned.strip_prefix(prefix) {
            cleaned = rest.trim().to_string();
            break;
        }
    }
    for suffix in [
        " patterns",
        " pattern",
        " concepts",
        " concept",
        " forms",
        " form",
    ] {
        if let Some(rest) = cleaned.strip_suffix(suffix) {
            cleaned = rest.trim().to_string();
            break;
        }
    }
    let alias = order_alias(&cleaned);
    if alias.is_empty() {
        return None;
    }
    catalog.all().find(|form| order_alias(&form.id) == alias)
}

fn scan_order_forms(catalog: &FormCatalog, question: &str) -> Vec<FormSpec> {
    let tokens: Vec<String> = question
        .to_ascii_lowercase()
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect();
    let mut candidates: Vec<(usize, usize, String)> = Vec::new();
    for form in catalog.all() {
        let alias: Vec<String> = order_alias(&form.id)
            .split_whitespace()
            .map(str::to_string)
            .collect();
        if alias.is_empty() || alias.len() > tokens.len() {
            continue;
        }
        for start in 0..=tokens.len().saturating_sub(alias.len()) {
            if tokens[start..start + alias.len()] == alias[..] {
                candidates.push((start, alias.len(), form.id.clone()));
                break;
            }
        }
    }
    candidates.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then(right.1.cmp(&left.1))
            .then(left.2.cmp(&right.2))
    });
    let mut occupied = vec![false; tokens.len()];
    let mut matched = Vec::new();
    let mut seen = BTreeSet::new();
    for (start, length, id) in candidates {
        if occupied[start..start + length].iter().any(|taken| *taken) {
            continue;
        }
        occupied[start..start + length].fill(true);
        if seen.insert(id.clone())
            && let Some(form) = catalog.all().find(|form| form.id == id)
        {
            matched.push(form.clone());
        }
    }
    matched
}

fn order_candidates(catalog: &FormCatalog, unknown: &[String]) -> Vec<String> {
    let tokens: BTreeSet<String> = unknown
        .iter()
        .flat_map(|term| {
            term.to_ascii_lowercase()
                .split(|ch: char| !ch.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect();
    let mut ids: Vec<String> = catalog
        .all()
        .filter(|form| {
            let alias = order_alias(&form.id);
            alias.split_whitespace().any(|word| tokens.contains(word))
        })
        .map(|form| form.id.clone())
        .collect();
    if ids.is_empty() {
        ids = catalog.all().map(|form| form.id.clone()).take(12).collect();
    }
    ids.sort();
    ids.dedup();
    ids.truncate(12);
    ids
}

enum OrderResolution {
    Forms(Vec<FormSpec>),
    Unknown {
        unknown: Vec<String>,
        candidates: Vec<String>,
    },
    Fallthrough,
}

/// A question is a source-free order question only when its order terms
/// actually resolve against the catalog (or name a missing catalog term).
/// Broad prose cues like "related" and "differ" also appear in ordinary
/// library questions and must not suppress source resolution.
fn is_resolved_order_question(question: &str) -> bool {
    let Some(parsed) = parse_order_question(question) else {
        return false;
    };
    let catalog = order_catalog();
    !matches!(
        resolve_order_question(&catalog, question, &parsed),
        OrderResolution::Fallthrough
    )
}

fn resolve_order_question(
    catalog: &FormCatalog,
    question: &str,
    parsed: &OrderQuestion,
) -> OrderResolution {
    if !parsed.terms.is_empty() {
        let mut resolved: Vec<FormSpec> = Vec::new();
        let mut unknown = Vec::new();
        for term in &parsed.terms {
            match resolve_order_term(catalog, term) {
                Some(form) => {
                    if !resolved.iter().any(|known| known.id == form.id) {
                        resolved.push(form.clone());
                    }
                }
                None => unknown.push(term.clone()),
            }
        }
        if unknown.is_empty() && resolved.len() >= 2 {
            return OrderResolution::Forms(resolved);
        }
        if !resolved.is_empty() && !unknown.is_empty() {
            return OrderResolution::Unknown {
                candidates: order_candidates(catalog, &unknown),
                unknown,
            };
        }
    }
    let scanned = scan_order_forms(catalog, question);
    if scanned.len() >= 2 {
        OrderResolution::Forms(scanned)
    } else {
        OrderResolution::Fallthrough
    }
}

fn order_atom_text(atom: &FormAtom) -> String {
    rheo_host::form_order::atom_label(atom)
}

fn order_connector_lines(higher: &HigherForm) -> Vec<String> {
    let mut lines = Vec::new();
    let members: Vec<&str> = higher.parents.keys().map(String::as_str).collect();
    lines.push(format!(
        "connector {} [{}] members: {}",
        higher.id,
        higher.tier.label(),
        members.join(", ")
    ));
    let mut common = Vec::new();
    if !higher.common_slots.is_empty() {
        common.push(format!(
            "slots: {}",
            higher
                .common_slots
                .iter()
                .map(|slot| slot.name.clone())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !higher.common_effects.is_empty() {
        common.push(format!("effects: {}", higher.common_effects.join(", ")));
    }
    if !higher.common_requires.is_empty() {
        common.push(format!("requires: {}", higher.common_requires.join(", ")));
    }
    if !higher.common_obligations.is_empty() {
        common.push(format!(
            "obligations: {}",
            higher.common_obligations.join(", ")
        ));
    }
    let body = rheo_host::form_order::body_common_labels(&higher.body);
    if !body.is_empty() {
        common.push(format!("body: {}", body.join(", ")));
    }
    lines.push(format!(
        "common: {}",
        if common.is_empty() {
            "none".to_string()
        } else {
            common.join("; ")
        }
    ));
    lines.push(format!(
        "differences: {} metadata, {} body",
        higher.variables.len(),
        higher.body_variables.len()
    ));
    for variable in &higher.variables {
        let values: Vec<String> = variable
            .values
            .iter()
            .map(|(parent, atoms)| {
                format!(
                    "{parent}={}",
                    atoms
                        .iter()
                        .map(order_atom_text)
                        .collect::<Vec<_>>()
                        .join("|")
                )
            })
            .collect();
        lines.push(format!(
            "  {} ({}): {}",
            variable.placeholder,
            variable.kind,
            values.join("; ")
        ));
    }
    if !higher.scope.excludes.is_empty() {
        lines.push(format!(
            "scope excludes: {}",
            higher.scope.excludes.join(", ")
        ));
    }
    for (id, parent) in &higher.parents {
        lines.push(format!(
            "parent {id} [{}] sources: {}",
            parent.tier.label(),
            parent.provenance.sources.join(", ")
        ));
    }
    lines
}

fn emit_order_refusal(options: &Options, code: &str, message: &str, next: rheo_effect::Next) -> u8 {
    if options.json {
        let envelope =
            rheo_effect::Envelope::refused(None, rheo_effect::Basis::Declared, code, message, next);
        emit_envelope(&envelope, options);
    } else {
        println!("{message}");
    }
    1
}

fn emit_order_rows(options: &Options, lines: &[String]) -> u8 {
    if options.json {
        let rows: Vec<Json> = lines
            .iter()
            .map(|line| {
                let (label, detail) = line.split_once(": ").unwrap_or(("note", line.as_str()));
                Json::object(vec![
                    ("label", Json::string(label)),
                    ("detail", Json::string(detail)),
                ])
            })
            .collect();
        let rows: Vec<plugin_api::Json> = rows.iter().map(plugin_json).collect();
        let mut envelope = rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, rows);
        envelope.reason_code = "order_answered".to_string();
        emit_envelope(&envelope, options);
    } else {
        for line in lines {
            println!("{line}");
        }
    }
    0
}

fn maybe_order_question(options: &mut Options) -> Option<u8> {
    let question = options.question().to_string();
    let parsed = parse_order_question(&question)?;
    // When an explicit document is provided and the question does not ask
    // about catalog forms/patterns, skip the multi-second `order_catalog()`
    // snapshot load so document comparisons (`difference between X and Y`)
    // answer directly from the named document.
    if !options.document.is_empty() && Path::new(&options.document).is_file() {
        let lower = question.to_ascii_lowercase();
        let asks_catalog = ["form", "forms", "pattern", "patterns", "catalog"]
            .iter()
            .any(|cue| {
                lower
                    .split(|ch: char| !ch.is_alphanumeric())
                    .any(|w| w == *cue)
            });
        if !asks_catalog {
            return None;
        }
    }
    let catalog = order_catalog();
    let forms = match resolve_order_question(&catalog, &question, &parsed) {
        OrderResolution::Fallthrough => return None,
        OrderResolution::Unknown {
            unknown,
            candidates,
        } => {
            let message = format!(
                "cannot resolve `{}` as a catalog form; known forms include: {}",
                unknown.join("`, `"),
                candidates.join(", ")
            );
            return Some(emit_order_refusal(
                options,
                "unknown_form",
                &message,
                rheo_effect::Next::question("Name two catalog forms, for example maze and collect"),
            ));
        }
        OrderResolution::Forms(forms) => forms,
    };
    let ids: Vec<&str> = forms.iter().map(|form| form.id.as_str()).collect();
    let cue = match parsed.cue {
        OrderCue::Common => "common form",
        OrderCue::Connect => "connection",
        OrderCue::Related => "relation",
        OrderCue::Differ => "difference",
    };
    let key_to_id: BTreeMap<String, String> = forms
        .iter()
        .map(|form| (form_key(form).0, form.id.clone()))
        .collect();
    let uncovered_ids = |keys: &[String]| -> Vec<String> {
        keys.iter()
            .map(|key| key_to_id.get(key).cloned().unwrap_or_else(|| key.clone()))
            .collect()
    };
    match rheo_reason::order::highest(&forms) {
        rheo_reason::order::Highest::Found(found) => {
            let mut lines = vec![format!(
                "answer ({cue}): {} share higher form {} [{}]",
                ids.join(" and "),
                found.form.id,
                found.form.tier.label()
            )];
            lines.extend(order_connector_lines(&found.form));
            if !found.uncovered.is_empty() {
                lines.push(format!(
                    "uncovered: {}",
                    uncovered_ids(&found.uncovered).join(", ")
                ));
            }
            Some(emit_order_rows(options, &lines))
        }
        rheo_reason::order::Highest::Frontier(items) => {
            let mut lines = vec![format!(
                "frontier ({cue}): {} incomparable maximal connectors for {}",
                items.len(),
                ids.join(" and ")
            )];
            for (index, item) in items.iter().enumerate() {
                lines.push(format!("option {}:", index + 1));
                lines.extend(order_connector_lines(&item.form));
                if !item.uncovered.is_empty() {
                    lines.push(format!(
                        "  uncovered: {}",
                        uncovered_ids(&item.uncovered).join(", ")
                    ));
                }
            }
            Some(emit_order_rows(options, &lines))
        }
        rheo_reason::order::Highest::Refused(refusal) => {
            let (code, message) = match refusal {
                rheo_reason::order::Refusal::NoCommonForm { members, .. } => (
                    "no_common_form",
                    format!(
                        "no common form: {} share no point of contact",
                        uncovered_ids(&members).join(" and ")
                    ),
                ),
                rheo_reason::order::Refusal::TooFew { members } => (
                    "too_few_forms",
                    format!("need at least two distinct forms; got {members}"),
                ),
                rheo_reason::order::Refusal::TooMany { members, cap } => (
                    "too_many_forms",
                    format!("{members} forms exceed the order bound of {cap}"),
                ),
                rheo_reason::order::Refusal::NotConnected { members } => (
                    "not_connected",
                    format!(
                        "a shared contact did not join {}",
                        uncovered_ids(&members).join(" and ")
                    ),
                ),
                rheo_reason::order::Refusal::Conflict { reason, .. } => {
                    ("order_conflict", reason.clone())
                }
                rheo_reason::order::Refusal::FuelExhausted { level, cap } => (
                    "fuel_exhausted",
                    format!("order level {level} exceeds cap {cap}"),
                ),
                rheo_reason::order::Refusal::MalformedGrid { reason, .. } => {
                    ("malformed_grid", (*reason).to_string())
                }
                rheo_reason::order::Refusal::Lossy { .. } => (
                    "lossy_unfold",
                    "the connector lost a member key".to_string(),
                ),
            };
            Some(emit_order_refusal(
                options,
                code,
                &message,
                rheo_effect::Next::question("Try two forms from the model catalog"),
            ))
        }
    }
}

struct CrossQuestion {
    sentence: String,
    target: Option<String>,
}

fn strip_prose_lead(text: &str) -> &str {
    let trimmed = text.trim();
    let lower = trimmed.to_ascii_lowercase();
    for lead in [
        "the sentence ",
        "this sentence ",
        "the prose ",
        "this prose ",
        "the claim ",
        "the text ",
    ] {
        if lower.starts_with(lead) {
            return trimmed[lead.len()..].trim();
        }
    }
    trimmed
}

fn is_this_target(text: &str) -> bool {
    matches!(
        text.trim()
            .trim_matches(['`', '"'])
            .to_ascii_lowercase()
            .as_str(),
        "this body"
            | "this code"
            | "this file"
            | "this rust body"
            | "this rust code"
            | "the body"
            | "the code"
            | "this function"
    )
}

fn parse_cross_order_question(question: &str) -> Option<CrossQuestion> {
    let trimmed = question.trim().trim_end_matches(['?', '.', '!']).trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.len() != trimmed.len() {
        return None;
    }
    if let Some(rest) = lower.strip_prefix("does ") {
        let cues = [
            " share a form with ",
            " share the same form as ",
            " have the same form as ",
            " match ",
            " correspond to ",
        ];
        let (at, cue_len) = cues
            .iter()
            .find_map(|cue| rest.find(cue).map(|at| (at, cue.len())))?;
        let left_start = "does ".len();
        let left = strip_prose_lead(trimmed[left_start..left_start + at].trim()).trim();
        let right = trimmed[left_start + at + cue_len..].trim();
        if left.is_empty() || right.is_empty() {
            return None;
        }
        return Some(CrossQuestion {
            sentence: left.to_string(),
            target: if is_this_target(right) {
                None
            } else {
                Some(right.trim_matches(['`', '"']).to_string())
            },
        });
    }
    if lower.starts_with("what form connects ") {
        let original = trimmed["what form connects ".len()..].trim();
        let (left, right) = original.rsplit_once(" and ")?;
        let left = left.trim();
        let right = right.trim().trim_matches(['`', '"']).trim();
        if left.is_empty() || right.is_empty() {
            return None;
        }
        return Some(CrossQuestion {
            sentence: left.to_string(),
            target: if is_this_target(right) {
                None
            } else {
                Some(right.to_string())
            },
        });
    }
    None
}

struct CrossTarget {
    path: PathBuf,
    function: Option<String>,
}

fn resolve_cross_path(raw: &str, root: Option<&Path>) -> Option<PathBuf> {
    let raw = raw.trim().trim_matches(['`', '"']).trim();
    if raw.is_empty() {
        return None;
    }
    let path = PathBuf::from(raw);
    if path.is_file() {
        return Some(path);
    }
    let rooted = root?.join(raw);
    rooted.is_file().then_some(rooted)
}

fn parse_cross_target(token: &str, root: Option<&Path>) -> Option<CrossTarget> {
    let token = token.trim().trim_matches(['`', '"']).trim();
    if token.is_empty() {
        return None;
    }
    if let Some(rest) = token.strip_prefix("function ")
        && let Some((name, path)) = rest.split_once(" in ")
        && let Some(path) = resolve_cross_path(path, root)
    {
        return Some(CrossTarget {
            path,
            function: Some(name.trim().trim_matches(['`', '"']).to_string()),
        });
    }
    if let Some((path, name)) = token.split_once(" function ")
        && let Some(path) = resolve_cross_path(path, root)
    {
        return Some(CrossTarget {
            path,
            function: Some(name.trim().trim_matches(['`', '"']).to_string()),
        });
    }
    for (at, _) in token.match_indices(':') {
        let path = token[..at].trim();
        let name = token[at + 1..].trim().trim_matches(['`', '"']);
        if !name.is_empty()
            && let Some(path) = resolve_cross_path(path, root)
        {
            return Some(CrossTarget {
                path,
                function: Some(name.to_string()),
            });
        }
    }
    if let Some((name, path)) = token.split_once(" in ")
        && let Some(path) = resolve_cross_path(path, root)
    {
        return Some(CrossTarget {
            path,
            function: Some(name.trim().trim_matches(['`', '"']).to_string()),
        });
    }
    resolve_cross_path(token, root).map(|path| CrossTarget {
        path,
        function: None,
    })
}

fn is_existing_code_path(token: &str, root: Option<&Path>) -> bool {
    parse_cross_target(token, root)
        .is_some_and(|target| rheo_code::code_reader::is_code_path(&target.path))
}

fn looks_like_code_target(token: &str) -> bool {
    let token = token.trim().trim_matches(['`', '"']).trim();
    token.contains('/')
        || token.contains(':')
        || token.ends_with(".rs")
        || token.contains(" in ")
        || token.starts_with("function ")
        || token.contains(" function ")
}

fn maybe_cross_order_question(args: &[String]) -> Result<Option<u8>, String> {
    let Some(common) = crate::route::parse_common(args)? else {
        return Ok(None);
    };
    let root = common.root.as_deref();
    let (question, explicit_source) = if common.prompts.is_empty() {
        let positionals = &common.positionals;
        if positionals.len() >= 2 && is_existing_code_path(&positionals[0], root) {
            (positionals[1..].join(" "), Some(positionals[0].clone()))
        } else {
            (positionals.join(" "), None)
        }
    } else {
        let source = common
            .positionals
            .first()
            .filter(|token| is_existing_code_path(token, root))
            .cloned();
        (common.prompts.join(" "), source)
    };
    let Some(parsed) = parse_cross_order_question(&question) else {
        return Ok(None);
    };
    let target_is_this = parsed.target.is_none();
    let has_explicit_source = explicit_source.is_some();
    let target = explicit_source.or(parsed.target);
    let Some(target) = target else {
        let options = Options {
            json: common.json,
            ..Options::default()
        };
        return Ok(Some(emit_order_refusal(
            &options,
            "missing_code_body",
            "name a Rust body file or pass it as the source",
            rheo_effect::Next::question(
                "Pass the Rust file: rheo ask <file.rs> \"does ... share a form with this body?\"",
            ),
        )));
    };
    let resolved = parse_cross_target(&target, root);
    let Some(resolved) = resolved else {
        if !has_explicit_source && !target_is_this && !looks_like_code_target(&target) {
            return Ok(None);
        }
        let options = Options {
            json: common.json,
            ..Options::default()
        };
        return Ok(Some(emit_order_refusal(
            &options,
            "unknown_code_body",
            &format!("`{target}` is not a Rust file"),
            rheo_effect::Next::question("Pass an existing Rust file path"),
        )));
    };
    let path = resolved.path;
    let source =
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let language = rheo_code::code_reader::language_of(&path);
    if language != rheo_code::code_reader::Language::Rust {
        let options = Options {
            json: common.json,
            ..Options::default()
        };
        return Ok(Some(emit_order_refusal(
            &options,
            "unsupported_language",
            &format!("`{}` is not a Rust file", path.display()),
            rheo_effect::Next::question("Pass a Rust file with a function body"),
        )));
    }
    let names = rheo_code::code_reader::function_names(language, &source);
    let mentioned: Vec<String> = names
        .iter()
        .filter(|name| question.contains(name.as_str()) || parsed.sentence.contains(name.as_str()))
        .cloned()
        .collect();
    let function = if let Some(function) = resolved.function {
        if names.iter().any(|name| name == &function) {
            function
        } else {
            let options = Options {
                json: common.json,
                ..Options::default()
            };
            return Ok(Some(emit_order_refusal(
                &options,
                "unknown_function",
                &format!("function `{function}` not found in `{}`", path.display()),
                rheo_effect::Next::question("Name an existing function"),
            )));
        }
    } else if mentioned.len() == 1 {
        mentioned[0].clone()
    } else if names.len() == 1 {
        names[0].clone()
    } else {
        let options = Options {
            json: common.json,
            ..Options::default()
        };
        let candidates = if names.is_empty() {
            "none".to_string()
        } else {
            names.join(", ")
        };
        return Ok(Some(emit_order_refusal(
            &options,
            "ambiguous_code_body",
            &format!(
                "name one function in `{}` (found: {candidates})",
                path.display()
            ),
            rheo_effect::Next::question("Name the function in the question"),
        )));
    };
    let Some(function_source) =
        rheo_code::code_reader::function_source(language, &source, &function)
    else {
        let options = Options {
            json: common.json,
            ..Options::default()
        };
        return Ok(Some(emit_order_refusal(
            &options,
            "unknown_function",
            &format!("function `{function}` not found in `{}`", path.display()),
            rheo_effect::Next::question("Name an existing function"),
        )));
    };
    let core = rheo_rust::code_prose::core_of(function_source)
        .or_else(|_| rheo_rust::core_ast::core_ir(&source, &function));
    let core = match core {
        Ok(core) => core,
        Err(reason) => {
            let options = Options {
                json: common.json,
                ..Options::default()
            };
            return Ok(Some(emit_order_refusal(
                &options,
                "unparsed_code_body",
                &format!("cannot lower `{function}` to CoreIR: {reason}"),
                rheo_effect::Next::question("Use a function body in the declared CoreIR fragment"),
            )));
        }
    };
    let spec = rheo_reason::spec::project_prose("prose", &parsed.sentence).or_else(|_| {
        rheo_reason::spec::project_state_claim("prose", &parsed.sentence)
            .ok_or_else(|| "prose sentence is outside the declared mechanism fragment".to_string())
    });
    let spec = match spec {
        Ok(spec) => spec,
        Err(reason) => {
            let options = Options {
                json: common.json,
                ..Options::default()
            };
            return Ok(Some(emit_order_refusal(
                &options,
                "unparsed_prose_claim",
                &reason,
                rheo_effect::Next::question(
                    "State the prose as a mechanism claim, for example: returns `1` when `n > 0`; otherwise `0`",
                ),
            )));
        }
    };
    let options = Options {
        json: common.json,
        ..Options::default()
    };
    let prose = rheo_reason::cross_order::CrossMember::spec("prose", spec);
    let code =
        rheo_reason::cross_order::CrossMember::core(format!("{}:{function}", path.display()), core);
    let line = rheo_code::code_reader::function_line(language, &source, &function);
    let code_ref = match line {
        Some(line) => format!("{}:{} (line {line})", path.display(), function),
        None => format!("{}:{}", path.display(), function),
    };
    match rheo_reason::order::highest(&[prose, code]) {
        rheo_reason::order::Highest::Found(found) => {
            let lines = vec![
                format!(
                    "answer (cross-IR form): prose and {code_ref} share form {}",
                    found.form.id
                ),
                format!("prose: {}", parsed.sentence),
                format!("code: {code_ref}"),
                format!(
                    "common atoms: {}; differences: {}",
                    found.form.common.atoms().len(),
                    found.form.differences.len()
                ),
            ];
            let fixed = Options {
                json: common.json,
                ..Options::default()
            };
            Ok(Some(emit_order_rows(&fixed, &lines)))
        }
        rheo_reason::order::Highest::Refused(refusal) => {
            let message = match refusal {
                rheo_reason::order::Refusal::NoCommonForm { .. } => {
                    format!("no shared form: prose and {code_ref} have no common distinction")
                }
                rheo_reason::order::Refusal::TooFew { members } => {
                    format!("need two distinct members; got {members}")
                }
                rheo_reason::order::Refusal::NotConnected { .. } => {
                    "a shared atom did not join the prose and code grids".to_string()
                }
                rheo_reason::order::Refusal::Conflict { reason, .. } => reason.clone(),
                rheo_reason::order::Refusal::FuelExhausted { level, cap } => {
                    format!("order level {level} exceeds cap {cap}")
                }
                rheo_reason::order::Refusal::MalformedGrid { reason, .. } => (*reason).to_string(),
                rheo_reason::order::Refusal::TooMany { members, cap } => {
                    format!("{members} members exceed the order bound of {cap}")
                }
                rheo_reason::order::Refusal::Lossy { .. } => {
                    "the connector lost a member key".to_string()
                }
            };
            Ok(Some(emit_order_refusal(
                &options,
                "no_common_form",
                &message,
                rheo_effect::Next::question(
                    "Use a prose sentence and body in the declared mechanism fragment",
                ),
            )))
        }
        rheo_reason::order::Highest::Frontier(items) => {
            let mut lines = vec![format!(
                "frontier (cross-IR form): {} incomparable connectors",
                items.len()
            )];
            for item in &items {
                lines.push(format!(
                    "connector {}: common atoms {}; differences {}",
                    item.form.id,
                    item.form.common.atoms().len(),
                    item.form.differences.len()
                ));
            }
            Ok(Some(emit_order_rows(&options, &lines)))
        }
    }
}

fn ask_one(options: &mut Options) -> Result<u8, String> {
    // A construction outside the grammar's goal set names the boundary; it is
    // never read as a document question, so no missing source can shadow it.
    if let crate::route::Request::Construct { prompt } = crate::route::classify(options.question())
        && !rheo_build::recognizes(&crate::plugin_host::clean_action_prompt(&prompt))
    {
        return Ok(refuse(options, &rheo_build::refusal(&prompt)));
    }
    if let Some(code) = maybe_order_question(options) {
        return Ok(code);
    }
    // 8.4: two or more named documents are one scope. The reader folds the
    // question, or compares the admitted claims when the cue asks how they
    // differ.
    if options.compare.len() >= 2 {
        return ask_compare(options);
    }
    // A pre-ledger answer is exact and self-contained. The first question
    // already passed `pre_resolve`; later questions in a multi-question
    // invocation need the same capability so a session seed can reach a roll.
    let registry = crate::plugin_host::CliRegistry::load();
    if let Some(output) = registry.resolve_pre(&crate::plugin_host::PreContext {
        question: options.question(),
        document: None,
    }) {
        if options.json {
            println!("{}", output.json);
        } else {
            println!("{}", output.text);
        }
        return Ok(output.exit);
    }
    // How-to command help: "how do I list files in bash by date modified?"
    // is answered by inspecting the command's own --help (attested flags
    // only), never by executing it and never by guessing a flag.
    if let Some((cmd, modifier)) = plugin_bash::how_to_command(options.question())
        && let Some((source, matched)) = rheo_host::cmd_help::lookup_command_flags(&cmd, &modifier)
        && !matched.is_empty()
    {
        let flags: Vec<String> = matched.iter().map(|(flag, _)| flag.clone()).collect();
        let quote = matched[0].1.trim();
        let detail = format!(
            "{} {} — attested in `{source}`: {quote}",
            cmd,
            flags.join(" ")
        );
        if options.json {
            let row = plugin_api::Json::object(vec![
                ("label", plugin_api::Json::string("answer")),
                ("detail", plugin_api::Json::string(detail)),
            ]);
            let envelope =
                rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, vec![row]);
            emit_envelope(&envelope, options);
        } else {
            println!("{detail}");
        }
        return Ok(0);
    }
    // A how-to question from the implicit library may need more than the
    // single BM25 winner: retrieve cited passages across multiple books before
    // falling through to single-document discovery. An explicit folder, reader,
    // or file keeps its named scope.
    if options.library_implicit
        && asks_how_to(options.question())
        && let Some(code) = answer_library_howto(options)?
    {
        return Ok(code);
    }
    // Prompt-only logic riddles are inquiries, not document questions.
    if options.library_entry.is_some()
        && let Some(code) = crate::complex_answer::answer_prompt(options.question(), options.json)
    {
        return Ok(code);
    }
    // Essence: "Summarize/Essence of/Brief me on/Tell me about/Explain X"
    // (and "What is X?" when X names a document) condenses that document.
    // An unresolved phrase falls through to the routes below.
    if let Some(phrase) = rheo_reason::inquiry::parse_essence_question(options.question())
        && let Some(code) = answer_essence(options, &phrase)
    {
        return Ok(code);
    }
    // S11: a prompt-only similarity question (the document came from the
    // library guess, not an explicit source) is an inquiry, not a book
    // search: no entity in the string below is special to this route.
    if options.library_entry.is_some()
        && let Some((left, right)) =
            rheo_reason::inquiry::parse_similarity_question(options.question())
    {
        return Ok(answer_similarity(options, &left, &right));
    }
    if options.library_entry.is_some()
        && let Some(attribution) =
            rheo_reason::inquiry::parse_attribution_question(options.question())
    {
        return Ok(answer_attribution(options, &attribution));
    }
    if options.library_entry.is_some()
        && let Some(choice) = rheo_reason::inquiry::parse_choice_question(options.question())
        && let Some(code) = answer_choice(options, &choice)
    {
        return Ok(code);
    }
    if options.library_entry.is_some()
        && let Some(choice) = rheo_reason::inquiry::parse_choice_question(options.question())
        && let Some(code) = answer_affordance(options, &choice)
    {
        return Ok(code);
    }
    if options.library_entry.is_some()
        && let Some(circle) = rheo_reason::inquiry::parse_circle_question(options.question())
        && let Some(code) = answer_circle(options, &circle)
    {
        return Ok(code);
    }
    if options.library_entry.is_some()
        && let Some(river) = rheo_reason::inquiry::parse_river_question(options.question())
        && let Some(code) = answer_river(options, &river)
    {
        return Ok(code);
    }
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
    let text = load_document_with_progress(
        &options.document,
        options.cache_dir.as_deref(),
        options.refresh,
        options.progress(),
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
    if let Some(statement) = rheo_reason::propositional::truth_query(options.question()) {
        return Ok(emit_propositional_answer(options, &full_text, &statement));
    }
    let title = full_text
        .chars()
        .take(6000)
        .collect::<String>()
        .to_lowercase();
    // A reader-owned shape answers in-process from the ask ledger: the same
    // cached index+graph the discovery subprocess loads, built (or reused
    // across this invocation's questions) instead of rebuilt per question.
    // JSON keeps the discovery shape; the test/cert gates route there too,
    // because discovery is what runs them. A matched profile owns its
    // document: its state relation and curated rows must not be shadowed,
    // so the reader yields there.
    let profile = load_profile(options.profile.as_deref(), &title)?;
    if profile.is_none()
        && !options.json
        && options.as_of.is_none()
        && options.test.is_none()
        && options.answer_cert.is_none()
        && options.cert.is_none()
        && let Some(shape) = rheo_read::query::reader_shape(options.question())
    {
        let Some((wordnet_dir, _)) = find_lexicons() else {
            return Err("no WordNet found; set RHEO_LEXICONS".to_string());
        };
        let roster = match &options.roster {
            Some(path) => Some(rheo_read::index::Roster::load(std::path::Path::new(path))?),
            None => None,
        };
        let roster_hash = rheo_read::knowledge::roster_digest(roster.as_ref());
        let document_hash = rheo_read::index::document_hash(&text);
        let ledger = match &options.ledger {
            Some((document, roster_key, ledger))
                if *document == document_hash && *roster_key == roster_hash =>
            {
                ledger.clone()
            }
            _ => {
                let states = match &options.states {
                    Some(path) => {
                        Some(rheo_read::states::States::load(std::path::Path::new(path))?)
                    }
                    None => None,
                };
                let cache_dir = options
                    .cache_dir
                    .as_deref()
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(rheo_read::knowledge::default_cache_dir);
                let ledger = std::sync::Arc::new(rheo_read::ask_ledger::load_or_build(
                    text.clone(),
                    roster,
                    states,
                    &wordnet_dir,
                    &cache_dir,
                )?);
                options.ledger = Some((document_hash, roster_hash, ledger.clone()));
                ledger
            }
        };
        if options.explain {
            if ledger.hit {
                eprintln!("ledger: cached {}", ledger.ledger_dir.display());
            } else if let Some(reason) = &ledger.miss_reason {
                eprintln!("ledger: rebuild ({reason})");
            }
        }
        let registry = rheo_read::plugin::default_registry();
        let mut reply = rheo_read::query::reply_with_plugins(
            options.question(),
            &rheo_read::query::ReaderContext {
                index: &ledger.index,
                graph: &ledger.graph,
                wordnet: &ledger.wordnet,
                registry: &registry,
                roster: ledger.roster.as_ref(),
            },
            None,
            Some(&ledger.text),
        )?;
        reply.support_profile = Some(rheo_reason::support::SupportProfile::english());
        reply.retry_support();
        if Path::new(&options.document).is_file() {
            reply.source = Path::new(&options.document)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
        }
        let answered = !matches!(
            reply.outcome(),
            rheo_read::query::Outcome::Unknown | rheo_read::query::Outcome::Refused
        );
        // A consistency refusal is the reader's answer; every other shape
        // yields on Unknown so the profile plan can own it.
        if answered || shape == rheo_read::query::ReaderShape::Consistency {
            println!("{reply}");
            return Ok(if reply.contradicted() {
                2
            } else if answered {
                0
            } else {
                1
            });
        }
    }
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
    let Some(profile) = profile else {
        if options.as_of.is_some() {
            return Err("`--as-of` requires a profile with a state relation".to_string());
        }
        if let Some(code) = answer_conjoined(&mut *options)? {
            return Ok(code);
        }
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
            if let Some(code) = answer_conjoined(&mut *options)? {
                return Ok(code);
            }
            return ask_discover(&discovery_args(options));
        }
        Err(refusal) if refusal.unknown => {
            if let Some(code) = answer_conjoined(&mut *options)? {
                return Ok(code);
            }
            return Ok(unknown(options, &refusal.message));
        }
        Err(refusal) => {
            if let Some(code) = answer_conjoined(&mut *options)? {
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
fn answer_conjoined(options: &mut Options) -> Result<Option<u8>, String> {
    let parts = split_conjoined_questions(options.question());
    if parts.len() <= 1 {
        return Ok(None);
    }
    let part_count = parts.len();
    let mut severity = 0u8;
    let mut prev_subject: Option<String> = None;
    for raw_part in parts {
        let cleaned = raw_part
            .trim()
            .trim_end_matches([',', ';'])
            .trim()
            .to_string();
        let part = match prev_subject.as_deref() {
            Some(subject) => rheo_read::query::resolve_adjacent_pronoun(&cleaned, subject),
            None => cleaned,
        };
        if let Some(subject) = rheo_read::query::extract_single_proper_subject(&part) {
            prev_subject = Some(subject);
        }
        let mut sub = options.clone();
        sub.questions = vec![part];
        severity = severity.max(ask_one(&mut sub)?);
        options.ledger = sub.ledger.clone();
    }
    let status = match severity {
        0 => "verified",
        2 => "contradiction",
        _ => "unknown",
    };
    let refusal = (severity != 0).then_some(status);
    if should_observe_inline_ledger()
        && let Some((participation, _)) = observe_options_prompt(options, refusal)
    {
        record_answer_outcome(
            options,
            &participation,
            status,
            &format!("conjoined:{status}:{part_count}"),
        );
    }
    Ok(Some(severity))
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

/// The value of a flag that takes one argument: the next token, with the
/// flag's own error, and the two-step index advance. One template, one row per
/// flag (the arm inversion).
fn next_value(
    rest: &[String],
    index: &mut usize,
    flag: &str,
    what: &str,
) -> Result<String, String> {
    let value = rest
        .get(*index + 1)
        .ok_or_else(|| format!("`{flag}` requires {what}"))?
        .clone();
    *index += 2;
    Ok(value)
}

/// The number of a flag that takes one argument: parse the next token,
/// refuse an absent or zero value with its message, and advance the
/// index by two. One template, one row per flag (the arm inversion).
/// Parse the next argument, refuse zero, and advance two (the arm inversion).
fn number<T>(args: &[String], index: &mut usize, msg: &str, pos: &str) -> Result<T, String>
where
    T: std::str::FromStr + Default + PartialEq,
{
    let value = args.get(*index + 1).ok_or_else(|| msg.to_string())?;
    let parsed: T = value.parse().map_err(|_| pos.to_string())?;
    if parsed == T::default() {
        return Err(pos.to_string());
    }
    *index += 2;
    Ok(parsed)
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
    let mut quiet = false;
    let mut library_entry: Option<String> = None;
    let mut model_id: Option<String> = None;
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
                profile = Some(next_value(rest, &mut index, "--profile", "a directory")?)
            }
            "--limit" => {
                limit = Some(number(
                    rest,
                    &mut index,
                    "`--limit` requires a number",
                    "`--limit` requires a positive number",
                )?)
            }
            "--cache-dir" => {
                cache_dir = Some(next_value(rest, &mut index, "--cache-dir", "a path")?)
            }
            "--constants" => {
                constants = Some(next_value(
                    rest,
                    &mut index,
                    "--constants",
                    "a Rust source",
                )?)
            }
            "--map" => {
                map_path = Some(next_value(
                    rest,
                    &mut index,
                    "--map",
                    "a term<TAB>SYMBOL file",
                )?)
            }
            "--lexicon" => lexicon = Some(next_value(rest, &mut index, "--lexicon", "a path")?),
            "--through-page" => {
                through_page = Some(number(
                    rest,
                    &mut index,
                    "`--through-page` requires a page number",
                    "`--through-page` requires a positive number",
                )?)
            }
            "--as-of" => {
                as_of = Some(number(
                    rest,
                    &mut index,
                    "`--as-of` requires a page number",
                    "`--as-of` requires a positive number",
                )?)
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
            "--section" => section = Some(next_value(rest, &mut index, "--section", "a number")?),
            "--pages" => pages = Some(next_value(rest, &mut index, "--pages", "A-B")?),
            "--through-scope" => {
                through_scope = Some(next_value(
                    rest,
                    &mut index,
                    "--through-scope",
                    "a scope id",
                )?)
            }
            "--against" => {
                against = Some(next_value(
                    rest,
                    &mut index,
                    "--against",
                    "a narrative .rhl",
                )?)
            }
            "--cert" => cert = Some(next_value(rest, &mut index, "--cert", "a path")?),
            "--test" => {
                test = Some(next_value(
                    rest,
                    &mut index,
                    "--test",
                    "`proof` or a JSON file",
                )?)
            }
            "--answer-cert" => {
                answer_cert = Some(next_value(rest, &mut index, "--answer-cert", "a path")?)
            }
            "--what-if" => {
                what_if = Some(next_value(
                    rest,
                    &mut index,
                    "--what-if",
                    "`<id>=false` or `auto`",
                )?)
            }
            "--top" => {
                top = Some(number(
                    rest,
                    &mut index,
                    "`--top` requires a number",
                    "`--top` requires a positive number",
                )?)
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--yes" | "-y" | "--write" => {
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
            "--model-only" => {
                index += 1;
            }
            "--library-only" => {
                index += 1;
            }
            "--quiet" => {
                quiet = true;
                index += 1;
            }
            "--retract" => {
                retract = Some(next_value(rest, &mut index, "--retract", "a ground atom")?)
            }
            "--query-atom" => {
                query_atom = Some(next_value(
                    rest,
                    &mut index,
                    "--query-atom",
                    "a ground atom",
                )?)
            }
            "--reader" | "--scope-tag" => {
                scope_tag = Some(next_value(
                    rest,
                    &mut index,
                    "--reader",
                    "a library entry name",
                )?)
            }
            "--roster" => roster = Some(next_value(rest, &mut index, "--roster", "a TSV")?),
            "--states" => states = Some(next_value(rest, &mut index, "--states", "a TSV")?),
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
        && !glob_like(first)
        && crate::library::scope_paths(first).is_err()
        && (crate::library::has_books() || first.split_whitespace().count() > 1)
    {
        let explicit_missing_path = first.split_whitespace().count() == 1
            && (first.contains('/') || rheo_code::code_reader::is_code_path(Path::new(first)));
        if explicit_missing_path {
            return Err(format!("{first} is not a file or a directory"));
        }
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
    // 8.4: the parse already took the first named document as the profile
    // document. A second named document in the same question is a comparison:
    // collect both into one scope and hand the question to the reader's fold.
    let mut compare: Vec<String> = Vec::new();
    for question in &mut questions {
        let (paths, cleaned) = documents_in_question(question);
        if paths.is_empty() {
            continue;
        }
        if let Some(first) = &prompt_document {
            compare.push(first.display().to_string());
        }
        for path in paths {
            compare.push(path.display().to_string());
        }
        *question = cleaned;
    }
    compare.dedup();
    if compare.len() < 2 {
        compare.clear();
    }
    let mut library_implicit = false;
    let document = if let Some(tag) = &scope_tag {
        tag.clone()
    } else {
        match document.or_else(|| prompt_document.map(|path| path.display().to_string())) {
            Some(doc) => doc,
            None if questions
                .iter()
                .any(|question| is_resolved_order_question(question)) =>
            {
                // A resolved form-order question needs no source attachment and
                // must not resolve a library book just to print its attribution.
                String::new()
            }
            None if crate::library::has_books() => {
                let hint_q = questions.first().map(String::as_str).unwrap_or("");
                let (path, entry, proposed_model) = crate::library::resolve_for_question(
                    hint_q,
                    top.unwrap_or(5),
                    cache_dir.as_deref(),
                    explain || why,
                    quiet,
                )?;
                library_entry = Some(entry);
                library_implicit = true;
                model_id = proposed_model;
                path
            }
            None if questions
                .iter()
                .any(|question| rheo_host::soft::has_declared_match(question)) =>
            {
                // A declared assertion answers its own yes/no question without
                // an attachment; the service applies the same law.
                String::new()
            }
            None => {
                return Err("no source named. Point at one:\n  \
                     rheo ask <file|folder> \"<question>\"\n  \
                     rheo ask \"audit <path>\"\n  \
                     rheo ask \"2+2\"\n\
                     Add a document with `rheo add <file>` to search a library."
                    .to_string());
            }
        }
    };
    // Smart source defaults: a glob or a library entry is a scope; a folder is
    // a scope only when the question carries an explicit `any`/`all` quantifier.
    let is_glob = glob_like(&document);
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
        let (path, entry) = crate::library::resolve_folder(
            Path::new(&document),
            hint_q,
            top.unwrap_or(5),
            cache_dir.as_deref(),
            refresh,
            quiet,
        )?;
        library_entry = Some(entry);
        path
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
    // One normalization point for routing: profile choice, scope cues, and
    // discovery see the same clause the reader answers. An indirect question
    // (`can you tell me …`) is its complement.
    for question in &mut questions {
        if let Some(clause) = rheo_read::query::embedded_question(question) {
            *question = clause;
        }
    }
    Ok(Options {
        document,
        compare,
        library_entry,
        library_implicit,
        model_id,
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
        quiet,
        ledger: None,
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

/// `@a.md` vs `@b.md`: load every named document into one reader scope. The
/// reader compares admitted claims when the question asks how they differ and
/// folds the question otherwise; either way every member is cited.
fn ask_compare(options: &Options) -> Result<u8, String> {
    if options.test.is_some() {
        return Err(
            "`--test` applies to profile-ledger answers; a document comparison does not carry it yet"
                .to_string(),
        );
    }
    let reader = reader_binary().ok_or_else(|| {
        "cannot find `rheo-read`; set RHEO_READ_BIN or build the workspace".to_string()
    })?;
    let mut command = Command::new(reader);
    rheo_effect::reader_contract(&mut command);
    // The parse removed the named paths; a comparison question would read as a
    // broken frame ("How does differ from ?"). Name the frame instead.
    let asked = if rheo_read::query::multidoc::is_document_comparison(options.question())
        && !rheo_read::query::multidoc::is_contradiction_question(options.question())
    {
        "How do these documents differ?".to_string()
    } else {
        options.question().to_string()
    };
    command.arg("--ask").arg("--question").arg(asked);
    for path in &options.compare {
        command.arg("--scope-text").arg(path);
    }
    command.arg(if options.all { "--all" } else { "--any" });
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
    if let Some(problem) = rheo_effect::stale_reader(&String::from_utf8_lossy(&output.stderr)) {
        return Err(problem);
    }
    std::io::stdout()
        .write_all(&output.stdout)
        .map_err(|error| format!("stdout: {error}"))?;
    std::io::stderr()
        .write_all(&output.stderr)
        .map_err(|error| format!("stderr: {error}"))?;
    Ok(output.status.code().unwrap_or(1) as u8)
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
    rheo_effect::reader_contract(&mut command);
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
    if let Some(problem) = rheo_effect::stale_reader(&String::from_utf8_lossy(&output.stderr)) {
        return Err(problem);
    }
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

/// A glob is one path-like token carrying a wildcard. A sentence's trailing `?`
/// is punctuation, not a wildcard: a prompt with spaces is never a glob. This
/// once made `rheo ask "What is the capital of France?"` answer "requires a
/// question" — the whole prompt was taken as a source.
fn glob_like(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty()
        && !value.contains(char::is_whitespace)
        && (value.contains('*') || value.contains('?'))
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

pub(crate) fn asks_how_to(question: &str) -> bool {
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

/// A how-to about the current workspace is a command question, not an
/// implicit-library evidence request.
pub(crate) fn asks_workspace_how_to(question: &str) -> bool {
    let lower = question.to_ascii_lowercase();
    [
        "this folder",
        "this directory",
        "this project",
        "this repo",
        "this repository",
        "this tree",
        "current folder",
        "current directory",
        "current project",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
}

/// Whether an implicit `ask` how-to should be answered from library evidence
/// before the command/code planners.
pub(crate) fn asks_library_how_to(question: &str) -> bool {
    asks_how_to(question)
        && !asks_workspace_how_to(question)
        && plugin_bash::how_to_command(question).is_none()
        && !plugin_bash::writes_named_file(&crate::plugin_host::clean_action_prompt(question))
}

/// Answer an implicit-library how-to before source resolution; explicit
/// folders, files, readers, and scope flags keep their named path.
fn maybe_library_howto(args: &[String]) -> Result<Option<ExitCode>, String> {
    if !crate::library::has_books() {
        return Ok(None);
    }
    let Some(common) = crate::route::parse_common(args)? else {
        return Ok(None);
    };
    if !asks_library_how_to(&common.prompt)
        || document_in_question(&common.prompt).is_some()
        || common.rest.iter().any(|arg| {
            matches!(
                arg.as_str(),
                "--document"
                    | "--profile"
                    | "--reader"
                    | "--scope-tag"
                    | "--through-scope"
                    | "--constants"
                    | "--map"
                    | "--against"
                    | "--cert"
                    | "--what-if"
            )
        })
    {
        return Ok(None);
    }
    for value in &common.positionals {
        if Path::new(value).is_file()
            || Path::new(value).is_dir()
            || glob_like(value)
            || (!value.contains(char::is_whitespace) && crate::library::scope_paths(value).is_ok())
        {
            return Ok(None);
        }
    }
    let options = Options {
        json: common.json,
        questions: vec![common.prompt],
        ..Options::default()
    };
    Ok(answer_library_howto(&options)?.map(ExitCode::from))
}

/// Answer an implicit-library how-to from cited passages per declared aspect
/// across matching books. This is evidence, not a synthesized procedure; a
/// partial evidence set names its missing aspects, and an all-missing aspect
/// set returns `Unknown` instead of falling through to a guessed procedure.
fn answer_library_howto(options: &Options) -> Result<Option<u8>, String> {
    let mut cache = BTreeMap::new();
    let (checked, report) = crate::library_evidence::collect(options.question(), 4, &mut cache);
    if !checked || report.aspects.is_empty() {
        return Ok(None);
    }
    let documents = report.documents();
    let cited = report.cited_count();
    let composed = report.composed_count();
    let all_missing = cited == 0;
    let summary = if composed > 0 {
        format!(
            "{} composed procedure(s), {} cited passage(s) from {} library document(s) across {} aspect(s)",
            composed,
            cited,
            documents.len(),
            report.aspects.len()
        )
    } else {
        format!(
            "{} cited passages from {} library document(s) across {} aspect(s); passages, not a procedure",
            cited,
            documents.len(),
            report.aspects.len()
        )
    };
    if options.json {
        let mut rows = vec![Json::object(vec![
            ("label", Json::string("answer")),
            ("detail", Json::string(summary.clone())),
            ("question", Json::string(options.question())),
        ])];
        for evidence in &report.aspects {
            let aspect = &evidence.aspect;
            let label = aspect.label();
            let status = if let Some(composition) = &evidence.composition {
                if composition.complete {
                    "composed"
                } else {
                    "partial"
                }
            } else if evidence.missing.is_some() {
                "missing"
            } else {
                "cited"
            };
            let detail = if let Some(composition) = &evidence.composition {
                format!(
                    "{label}: {} from {} ({} step(s))",
                    if composition.complete {
                        "procedure"
                    } else {
                        "incomplete procedure"
                    },
                    composition.document,
                    composition.steps.len()
                )
            } else {
                match &evidence.missing {
                    Some(missing) => format!("{label}: missing — {missing}"),
                    None => format!("{label}: {} cited passage(s)", evidence.passages.len()),
                }
            };
            let mut aspect_row = vec![
                ("label", Json::string("aspect")),
                ("detail", Json::string(detail)),
                ("aspect", Json::string(aspect.kind.id())),
                ("aspect_label", Json::string(&label)),
                ("status", Json::string(status)),
                (
                    "terms",
                    Json::array(aspect.terms.iter().map(Json::string).collect()),
                ),
                (
                    "language",
                    aspect
                        .language
                        .as_deref()
                        .map(Json::string)
                        .unwrap_or(Json::Null),
                ),
                (
                    "missing",
                    evidence
                        .missing
                        .as_deref()
                        .map(Json::string)
                        .unwrap_or(Json::Null),
                ),
                ("tier", Json::string("Observed")),
            ];
            if let Some(composition) = &evidence.composition {
                let steps: Vec<Json> = composition
                    .steps
                    .iter()
                    .enumerate()
                    .map(|(index, step)| {
                        Json::object(vec![
                            ("index", Json::number((index + 1) as f64)),
                            (
                                "marker",
                                step.marker
                                    .as_deref()
                                    .map(Json::string)
                                    .unwrap_or(Json::Null),
                            ),
                            ("page", Json::number(step.page as f64)),
                            ("sentence", Json::string(&step.sentence)),
                            (
                                "proof",
                                Json::string(rheo_reason::reader_cert::source_proof(
                                    step.page,
                                    &step.sentence,
                                )),
                            ),
                        ])
                    })
                    .collect();
                aspect_row.push((
                    "composition",
                    Json::object(vec![
                        ("kind", Json::string("procedure")),
                        (
                            "status",
                            Json::string(if composition.complete {
                                "composed"
                            } else {
                                "partial"
                            }),
                        ),
                        ("document", Json::string(&composition.document)),
                        ("topic", Json::string(&composition.topic)),
                        ("steps", Json::Array(steps)),
                        (
                            "gaps",
                            Json::Array(composition.gaps.iter().map(Json::string).collect()),
                        ),
                    ]),
                ));
            }
            rows.push(Json::object(aspect_row));
            if let Some(composition) = &evidence.composition {
                for (index, step) in composition.steps.iter().enumerate() {
                    rows.push(Json::object(vec![
                        ("label", Json::string("step")),
                        (
                            "detail",
                            Json::string(format!(
                                "{} p{} — \"{}\" [Observed]",
                                composition.document, step.page, step.sentence
                            )),
                        ),
                        ("document", Json::string(&composition.document)),
                        ("page", Json::number(step.page as f64)),
                        ("quote", Json::string(&step.sentence)),
                        (
                            "marker",
                            step.marker
                                .as_deref()
                                .map(Json::string)
                                .unwrap_or(Json::Null),
                        ),
                        ("index", Json::number((index + 1) as f64)),
                        (
                            "proof",
                            Json::string(rheo_reason::reader_cert::source_proof(
                                step.page,
                                &step.sentence,
                            )),
                        ),
                        ("aspect", Json::string(aspect.kind.id())),
                        ("aspect_label", Json::string(&label)),
                        ("tier", Json::string("Observed")),
                    ]));
                }
                for gap in &composition.gaps {
                    rows.push(Json::object(vec![
                        ("label", Json::string("gap")),
                        ("detail", Json::string(gap)),
                        ("aspect", Json::string(aspect.kind.id())),
                        ("aspect_label", Json::string(&label)),
                    ]));
                }
            }
            for passage in &evidence.passages {
                rows.push(Json::object(vec![
                    ("label", Json::string("witness")),
                    (
                        "detail",
                        Json::string(format!(
                            "{} p{} — \"{}\" [Observed]",
                            passage.document, passage.page, passage.quote
                        )),
                    ),
                    ("document", Json::string(&passage.document)),
                    ("page", Json::number(passage.page as f64)),
                    ("quote", Json::string(&passage.quote)),
                    (
                        "matched",
                        Json::array(passage.matched.iter().map(Json::string).collect()),
                    ),
                    ("aspect", Json::string(aspect.kind.id())),
                    ("aspect_label", Json::string(&label)),
                    ("tier", Json::string("Observed")),
                ]));
            }
        }
        let rows: Vec<plugin_api::Json> = rows.iter().map(plugin_json).collect();
        let mut envelope = rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, rows);
        if all_missing {
            envelope = envelope.with_status(rheo_effect::Status::Unknown);
            envelope.reason_code = "no_attested_passage".to_string();
            envelope.reason = report
                .aspects
                .iter()
                .filter_map(|evidence| evidence.missing.clone())
                .collect::<Vec<_>>()
                .join("; ");
        } else if composed > 0 {
            envelope.reason_code = "procedure".to_string();
        } else {
            envelope.reason_code = "passages".to_string();
        }
        emit_envelope(&envelope, options);
    } else {
        println!("question: {}", options.question());
        if composed > 0 {
            println!(
                "sources: {} library document(s); {} composed procedure(s), {} cited passage(s) across {} aspect(s)",
                documents.len(),
                composed,
                cited,
                report.aspects.len()
            );
        } else {
            println!(
                "sources: {} library document(s); {} cited passage(s) across {} aspect(s); passages, not a procedure",
                documents.len(),
                cited,
                report.aspects.len()
            );
        }
        for evidence in &report.aspects {
            let label = evidence.aspect.label();
            if evidence.passages.is_empty() {
                if let Some(missing) = &evidence.missing {
                    println!("aspect {label}: missing — {missing} [Observed]");
                }
                continue;
            }
            if let Some(composition) = &evidence.composition {
                println!(
                    "aspect {label}: {} from {} ({} step(s))",
                    if composition.complete {
                        "procedure"
                    } else {
                        "incomplete procedure"
                    },
                    composition.document,
                    composition.steps.len()
                );
                for (index, step) in composition.steps.iter().enumerate() {
                    println!("  {}. [p{}] {}", index + 1, step.page, step.sentence.trim());
                }
                for gap in &composition.gaps {
                    println!("  gap: {gap}");
                }
                continue;
            }
            println!(
                "aspect {label}: {} cited passage(s)",
                evidence.passages.len()
            );
            for passage in &evidence.passages {
                println!(
                    "  - {} p{} — \"{}\" [Observed] (matched: {})",
                    passage.document,
                    passage.page,
                    passage.quote,
                    passage.matched.join(", ")
                );
            }
        }
        if composed > 0 {
            println!(
                "note: composed procedures copy source sentences verbatim; each step has a page span; gaps and missing aspects are named, never synthesized"
            );
        } else {
            println!(
                "note: passages, not a procedure; each quote is from the named library document; missing aspects are named, never synthesized"
            );
        }
    }
    Ok(Some(if all_missing { 1 } else { 0 }))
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
    if let Some(entry) = &options.library_entry {
        args.push(format!("--library-entry={entry}"));
    }
    if let Some(model_id) = &options.model_id {
        args.push(format!("--model-id={model_id}"));
    }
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
    if options.suggest {
        // The asker's suggest intent drives the reader's suggest branch; it
        // was dropped, so `--suggest --json` answered nothing.
        args.push("--suggest".to_string());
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

fn print_soft_answer(
    question: &str,
    fact: &rheo_host::soft::SoftAssertion,
    agrees: bool,
    json: bool,
    document: &str,
) {
    let outcome = rheo_host::turn::soft_declared_outcome(fact, agrees, fact.turn, question);
    if json {
        let rendered = outcome.json.to_string();
        let target = if document.is_empty() {
            Path::new(".")
        } else {
            Path::new(document)
        };
        crate::json_out::print_json_text(&rendered, target);
    } else {
        println!("{}", outcome.render(false));
    }
}

fn autocorrect_questions(options: &mut Options) {
    if options.questions.is_empty() || !Path::new(&options.document).is_file() {
        return;
    }
    if options
        .questions
        .iter()
        .all(|question| correction_candidates(question).is_empty())
    {
        return;
    }
    let Ok(text) = load_document_with_progress(
        &options.document,
        options.cache_dir.as_deref(),
        options.refresh,
        options.progress(),
    ) else {
        return;
    };
    // Only first-letter/length neighbours of a correctable word can be the
    // word itself or its one-edit replacement, so the vocabulary is built
    // from those tokens alone; a question with no correctable word never
    // loads the document.
    let candidates: Vec<String> = options
        .questions
        .iter()
        .flat_map(|question| correction_candidates(question))
        .collect();
    if candidates.is_empty() {
        return;
    }
    let wanted: BTreeSet<(char, usize)> = candidates
        .iter()
        .filter_map(|word| {
            let first = word.chars().next()?;
            let length = word.chars().count();
            Some([
                (first, length),
                (first, length.saturating_sub(1)),
                (first, length + 1),
            ])
        })
        .flatten()
        .collect();
    let pages = parse_pages(&text);
    let mut vocabulary = BTreeSet::new();
    for page in &pages {
        for token in normalize(&page.text).split_whitespace() {
            let length = token.chars().count();
            if length >= 3
                && token.chars().all(char::is_alphabetic)
                && token
                    .chars()
                    .next()
                    .is_some_and(|first| wanted.contains(&(first, length)))
            {
                vocabulary.insert(token.to_string());
            }
        }
    }
    if vocabulary.is_empty() {
        return;
    }
    let wordnet = find_lexicons().and_then(|(dir, _)| {
        rheo_read::wordnet::WordNet::load_cached(
            &dir,
            Some(&rheo_read::wordnet::shared_cache_dir()),
        )
        .ok()
    });
    for question in &mut options.questions {
        let (corrected, corrections) = autocorrect(question, &vocabulary, wordnet.as_ref());
        if !corrections.is_empty() {
            for (from, to) in corrections {
                eprintln!("autocorrect: `{from}` -> `{to}`");
            }
            *question = corrected;
        }
    }
}

/// Whether the question's first token is an auxiliary (`does`, `is`, ...),
/// which makes its words grammar-sensitive for autocorrect.
fn leading_auxiliary(question: &str) -> bool {
    question
        .split(|ch: char| !ch.is_alphabetic())
        .next()
        .is_some_and(|word| {
            matches!(
                word.to_lowercase().as_str(),
                "does"
                    | "do"
                    | "did"
                    | "can"
                    | "could"
                    | "will"
                    | "would"
                    | "should"
                    | "must"
                    | "may"
                    | "might"
                    | "is"
                    | "are"
                    | "was"
                    | "were"
            )
        })
}

/// The words `autocorrect` would consider rewriting, by its own eligibility
/// rules minus the vocabulary-membership test (which needs the document).
/// A question with no such word needs no vocabulary at all.
fn correction_candidates(question: &str) -> Vec<String> {
    let auxiliary = leading_auxiliary(question);
    let mut candidates = Vec::new();
    let mut first_word = true;
    let chars: Vec<char> = question.chars().collect();
    let mut index = 0usize;
    while index < chars.len() {
        if !chars[index].is_alphabetic() {
            index += 1;
            continue;
        }
        let start = index;
        while index < chars.len() && chars[index].is_alphabetic() {
            index += 1;
        }
        let word: String = chars[start..index].iter().collect();
        let lower = word.to_lowercase();
        if !first_word
            && !auxiliary
            && word == lower
            && lower.chars().count() >= 5
            && !rheo_simplify::is_protected_intent_word(&lower)
        {
            candidates.push(lower);
        }
        first_word = false;
    }
    candidates
}

fn autocorrect(
    question: &str,
    vocabulary: &BTreeSet<String>,
    wordnet: Option<&rheo_read::wordnet::WordNet>,
) -> (String, Vec<(String, String)>) {
    let mut out = String::with_capacity(question.len());
    let mut corrections = Vec::new();
    let chars: Vec<(usize, char)> = question.char_indices().collect();
    let mut index = 0usize;
    // The first word is the command or imperative (`describe`, `compact`,
    // `explain`). Correcting it turns a request into a third-person statement;
    // a typo there is better left for the user to see than silently rewritten.
    let mut first_word = true;
    // A polar question's words are grammar-sensitive: `does the document
    // contradict itself?` must not become `contradicts`. A silent rewrite
    // there can invert the question, so the question is left as asked.
    let leading_auxiliary = leading_auxiliary(question);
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
            && !leading_auxiliary
            && *word == lower
            && length >= 5
            && !rheo_simplify::is_protected_intent_word(&lower)
            && !vocabulary.contains(&lower)
            && !wordnet.is_some_and(|wordnet| wordnet.is_content(&lower))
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
    let quiet = args.iter().any(|arg| arg == "--quiet");
    let (positionals, mut rest) = split_discover(args);
    // A library-resolved document names its entry for the envelope basis; the
    // marker is consumed here and passed to the reader as an env channel.
    let mut library_entry = match rest
        .iter()
        .position(|arg| arg.starts_with("--library-entry="))
    {
        Some(at) => {
            let entry = rest[at]["--library-entry=".len()..].to_string();
            rest.remove(at);
            Some(entry)
        }
        None => None,
    };
    let model_id = match rest.iter().position(|arg| arg.starts_with("--model-id=")) {
        Some(at) => {
            let id = rest[at]["--model-id=".len()..].to_string();
            rest.remove(at);
            Some(id)
        }
        None => None,
    };
    if (support_test || answer_cert.is_some()) && !rest.iter().any(|arg| arg == "--json") {
        rest.push("--json".to_string());
        eprintln!("note: discovery certificate/support gate forces JSON");
    }
    let cache = rest_cache(args);
    let (document, question) = if positionals.is_empty() && suggest && crate::library::has_books() {
        let (path, entry, _model_id) =
            crate::library::resolve_for_question("", 5, cache.as_deref(), false, quiet)?;
        library_entry = Some(entry);
        (path, None)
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
        let progress =
            rheo_host::DocProgress::detect(quiet, rest.iter().any(|arg| arg == "--json"));
        let text = load_document_with_progress(&document, cache.as_deref(), false, progress)?;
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
    rheo_effect::reader_contract(&mut command);
    if let Some(entry) = &library_entry {
        command.env("RHEO_LIBRARY_ENTRY", entry);
    }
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
            write_discovery_cert(
                &value,
                question.as_deref().unwrap_or_default(),
                &document,
                Path::new(&path),
            )?;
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
        if code == 0
            && let Some(q) = &question
        {
            let stdout_text = String::from_utf8_lossy(&output.stdout);
            let answer_text = if json {
                serde_json::from_str::<serde_json::Value>(stdout_text.trim())
                    .ok()
                    .and_then(|value| {
                        value
                            .get("rows")
                            .and_then(serde_json::Value::as_array)
                            .and_then(|rows| rows.first())
                            .and_then(|row| row.get("detail"))
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_string)
                    })
                    .unwrap_or_else(|| stdout_text.to_string())
            } else {
                stdout_text.to_string()
            };
            if let Err(gap) = rheo_host::holon_router::check_question_answer_fit(q, &answer_text) {
                if json {
                    let mut envelope = rheo_effect::Envelope::refused(
                        Some(document.clone()),
                        rheo_effect::Basis::Explicit {
                            target: document.clone(),
                        },
                        "missing_mechanism",
                        &gap.reason,
                        rheo_effect::Next::question(&gap.next),
                    );
                    envelope = envelope.with_status(rheo_effect::Status::Unknown);
                    crate::json_out::print_envelope(&envelope, Path::new(&document));
                } else {
                    println!("unknown: {}\nnext: {}", gap.reason, gap.next);
                }
                return Ok(1);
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
                // The one envelope: the count is the answer, each attested
                // template is a witness with its source and quote.
                let mut rows = vec![Json::object(vec![
                    ("label", Json::string("answer")),
                    (
                        "detail",
                        Json::string(format!("{} attested suggestions", found.lines.len())),
                    ),
                    ("question", Json::string(q)),
                    ("count", Json::number(found.lines.len())),
                    ("suggested_not_observed", Json::bool(true)),
                ])];
                for (cmd_line, quote) in &found.lines {
                    rows.push(Json::object(vec![
                        ("label", Json::string("witness")),
                        ("detail", Json::string(cmd_line)),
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
                    ]));
                }
                let rows: Vec<plugin_api::Json> = rows.iter().map(plugin_json).collect();
                let mut envelope =
                    rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, rows);
                envelope.reason_code = "suggested".to_string();
                crate::json_out::print_envelope(&envelope, Path::new(&document));
            } else {
                println!("question: {q}");
                if !quiet {
                    eprintln!("source: {}", found.source);
                }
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
    let output = command
        .output()
        .map_err(|error| format!("rheo-read: {error}"))?;
    let code = output.status.code().unwrap_or(3);
    if let Some(problem) = rheo_effect::stale_reader(&String::from_utf8_lossy(&output.stderr)) {
        if json {
            let mut envelope = rheo_effect::Envelope::refused(
                Some(document.clone()),
                rheo_effect::Basis::Explicit {
                    target: document.clone(),
                },
                "stale_reader",
                &problem,
                rheo_effect::Next::command("cargo build -p rheo-read"),
            );
            envelope.reason = problem.clone();
            crate::json_out::print_envelope(&envelope, Path::new(&document));
        } else {
            eprintln!("refused: {problem}");
        }
        return Ok(1);
    }
    let discovery_trimmed = String::from_utf8_lossy(&output.stdout)
        .trim_start()
        .to_string();
    if !json
        && Path::new(&document).is_file()
        && !discovery_trimmed.starts_with("refused:")
        && !discovery_trimmed.starts_with("unknown:")
        && let Some(name) = Path::new(&document).file_name()
    {
        println!("source: {}", name.to_string_lossy());
    }
    write_reader_output(&output, json, model_id.as_deref(), Path::new(&document))?;
    std::io::stderr()
        .write_all(&output.stderr)
        .map_err(|error| format!("stderr: {error}"))?;
    Ok(code as u8)
}

/// Relay a reader answer; pin the verified model snapshot, and when the shape
/// model proposed the library candidate, pin `model_id` on the machine answer.
fn write_reader_output(
    output: &std::process::Output,
    json: bool,
    model_id: Option<&str>,
    target: &Path,
) -> Result<(), String> {
    if json && let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
        let mut changed = rheo_host::session::pin_model_snapshot(&mut value, target);
        if let Some(model_id) = model_id
            && let Some(object) = value.as_object_mut()
        {
            object.insert("model_id".to_string(), serde_json::json!(model_id));
            changed = true;
        }
        if changed {
            let text = serde_json::to_string(&value).map_err(|error| error.to_string())?;
            println!("{text}");
            return Ok(());
        }
    }
    std::io::stdout()
        .write_all(&output.stdout)
        .map_err(|error| format!("stdout: {error}"))
}

fn support_gate_json(stdout: &str) -> Result<(usize, usize), String> {
    let value: serde_json::Value =
        serde_json::from_str(stdout).map_err(|error| format!("discovery JSON: {error}"))?;
    let mut checked = 0usize;
    let mut provenance = 0usize;
    for key in ["rows", "witnesses"] {
        if let Some(rows) = value.get(key).and_then(|rows| rows.as_array()) {
            for row in rows {
                if !is_witness_row(row) {
                    continue;
                }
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
                if !is_witness_row(row) {
                    continue;
                }
                check_support_row(row, &mut checked, &mut provenance)?;
            }
        }
    }
    Ok((checked, provenance))
}

/// An envelope carries the answer as `rows[0]`; only its witnesses have a
/// span to gate. A row from the older flat shapes has no label and is checked.
fn is_witness_row(row: &serde_json::Value) -> bool {
    row.get("label")
        .and_then(|label| label.as_str())
        .is_none_or(|label| label == "witness")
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
pub(crate) fn find_lexicons() -> Option<(std::path::PathBuf, Option<std::path::PathBuf>)> {
    rheo_host::paths::find_lexicons()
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
    // `rheo` embeds `rheo_read::cli`; no separate binary is required.
    if exe.file_name().and_then(|name| name.to_str()) == Some("rheo") {
        return Some(exe);
    }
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
fn print_help() {
    print!(
        r#"usage: rheo ask <source> "<question>" [-p "<question>" ...] [options]

A source is a document, folder, path glob, or library entry. The document
profile defines relations, cues, roles, entities, scopes, and labels; the CLI
hard-codes none of them.

A code inventory is a question: `rheo ask "audit <path>"` (also
`"review <path>"` or `"code review <path>"`) lists every function in a Rust,
TypeScript, Python, or WGSL file or directory with the explainer's verdict.

An image assessment is `rheo ask "assess <image.jpg|png>"` (also `inspect`):
a local Gemma-4-12B via llama.cpp describes the scene; advisory, not attested.
A short video is `rheo ask "assess <clip.mp4|webm>"`: up to 4 seconds, decoded
by the server at 6 fps with 1024 image tokens and a 32k context (the one-shot
fallback samples up to four frames); a longer clip refuses (trim it first).
An image or video source with any question is the focused assessment:
`rheo ask <image.jpg|png> "Analyze this frame for clipping."`.
Only one frame is accepted per request (two-frame panel review is disabled for
now; `--panels 2`/`2x1` and `--roles` refuse).

Tool calls, plans, and prose edits (JSON in the question):
      {{"tool":"read","arguments":{{"filePath":"a.md"}}}}   execute a local read/grep/glob
      {{"tool":"webfetch","arguments":{{"url":"..."}}}}     ask the agent to call a web tool
      {{"lookup":{{"url":"...","query":"..."}}}}            print a read-only lookup plan
      replace "old" with "new" in a.md [and overwrite]  preview a prose span edit

Options:
      --profile DIR      Profile directory (default: auto-detect by title)
      --as-of N          Answer a state relation at page N (alive/dead)
      --through-page N   Scope events through this page
      --through-scope ID Scope events through this profile scope
      --reader NAME      Answer from one library entry (a book or folder)
      --any | --all      Scope quantifier: some document / every document
      --limit N          Entity proxy size (default: profile limit)
      --against FILE     Validate the answer against a narrative .rhl
      --timeout SECS     Wall-clock budget for one external phase (repair, LSP, cargo)
      --constants FILE   Rust source for a cross-domain join
      --map FILE         `term<TAB>SYMBOL` map for the join
      --refresh          Re-extract a PDF; ignore the text cache
      --cache-dir DIR    PDF text cache (default: XDG cache)
      --root DIR         Action plan sandbox root (default: .)
      --allow-unsandboxed  Run without bwrap (explicit opt-out)
      --suggest          Ask for answerable questions instead of an answer
      --json             Machine-readable answer: status, reason, rows
      --model-only       Answer a bare question from domain-model.rheom, ignoring the library
      --library-only     Force the library answer path (default when library has books)
      --quiet            Suppress the library source/attribution on stderr
      --explain          Show profile, method, gate counts, refused candidates
      --why              Show why the first witness won (discovery/scope)
  -p, --question Q       Ask another question in the same invocation
  -h, --help             Show this help

Sources:
  A document answers alone. A path glob or library entry is a scope; a folder
  is a scope only when the question starts with `any`/`all`, otherwise the best
  matching document loads. The question may carry the quantifier:
    rheo ask books "who was possessed?"
    rheo ask "*.txt" "what is a shell?"
    rheo ask books "does any of the books mention gold?"

Action prompts (create/make/write/cd/run/list files) print a numbered bash
plan, ask for approval, then run it in a sandbox and verify the effects.

Discovery finds WordNet/VerbNet from RHEO_LEXICONS, the current directory, or
the checkout above the binary. A document with no profile falls back to
discovery, so `rheo ask book.pdf "who died?"` works with no flags.

Compaction (one law across logic, code, and prose):
  rheo ask doc.md "summarize this file"
  rheo ask doc.md --chapter 15 "compact this"
  rheo ask 'report ./'
  rheo ask '@docs/guide.md what is the cache?'
  rheo ask '@crates/foo compact dead code'
  rheo ask --root crates/foo "compact dead code"
  rheo ask --root crates/foo "compact dead code and save"
  rheo ask --root crates/foo "compact dead code and overwrite"

The answer is a cited table plus caveats, or unknown. Absence is not evidence
of absence.
"#
    );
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
        let rendered = Json::object(vec![
            ("document", Json::string(&options.document)),
            ("question", Json::string(options.question())),
            ("plan", Json::Array(vec![Json::string("claims")])),
            ("claims", Json::Array(items)),
            (
                "method",
                Json::string("engine facts + lexicon phrases + source spans"),
            ),
        ])
        .render();
        crate::json_out::print_json_text(&rendered, envelope_target(options));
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

enum ClaimsIntent {
    All,
    About(String),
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
    load_document_with_progress(
        path,
        cache_dir,
        refresh,
        rheo_host::DocProgress::detect(false, false),
    )
}

pub(crate) fn load_document_with_progress(
    path: &str,
    cache_dir: Option<&str>,
    refresh: bool,
    progress: rheo_host::DocProgress,
) -> Result<String, String> {
    rheo_host::load_document_with(
        path,
        cache_dir.map(Path::new),
        &pdf_script_path(),
        refresh,
        progress,
    )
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
/// A document named in the prompt and resolved under `--root`. A bare name
/// that exists only relative to the root still counts.
/// Rewrite a bare document token under `--root` to its absolute path, so the
/// existing document resolver sees the file the user named.
pub(crate) fn absolutize_documents(args: &[String]) -> Vec<String> {
    let Some(root) = args
        .windows(2)
        .find(|pair| pair[0] == "--root")
        .map(|pair| PathBuf::from(&pair[1]))
    else {
        return args.to_vec();
    };
    // Resolve the root once to an absolute path. A relative root joined with
    // a relative token would otherwise double the root inside the sandbox.
    let root = if root.is_absolute() {
        root
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(&root))
            .unwrap_or(root)
    };
    let mut out = Vec::with_capacity(args.len());
    for (index, arg) in args.iter().enumerate() {
        let is_root_value = index
            .checked_sub(1)
            .and_then(|previous| args.get(previous))
            .is_some_and(|previous| previous == "--root");
        if is_root_value || arg.starts_with("--") {
            out.push(arg.clone());
            continue;
        }
        // A transform names its own path under the root; the citation is that
        // request path, not an absolute one.
        if arg.trim_start().starts_with("replace ") {
            out.push(arg.clone());
            continue;
        }
        let mut rewritten = String::new();
        let mut changed = false;
        let mut token = String::new();
        let mut quote: Option<char> = None;
        let flush = |token: &mut String, rewritten: &mut String, changed: &mut bool| {
            if token.is_empty() {
                return;
            }
            let marked = token.strip_prefix('@').unwrap_or(token.as_str());
            let path = root.join(marked);
            // A source (a document or a code file) named relative to `--root`
            // is resolved there, so the audit/ask form does not depend on the
            // caller's cwd. Only an existing file under root is rewritten: a
            // mention like `observed_level.rs` in a question is not the root
            // path by accident. A path that already exists from the cwd is
            // left alone, and a non-source token is never rewritten.
            let source = path.is_file()
                && (is_document_file(&path) || rheo_code::code_reader::is_code_path(&path));
            if source && !marked.is_empty() && !Path::new(marked).exists() {
                *changed = true;
                if token.starts_with('@') {
                    rewritten.push('@');
                }
                rewritten.push_str(&path.display().to_string());
            } else {
                rewritten.push_str(token);
            }
            token.clear();
        };
        for ch in arg.chars() {
            if let Some(open) = quote {
                rewritten.push(ch);
                if ch == open {
                    quote = None;
                }
                continue;
            }
            match ch {
                '"' | '\'' => {
                    flush(&mut token, &mut rewritten, &mut changed);
                    quote = Some(ch);
                    rewritten.push(ch);
                }
                ' ' | '\t' | '\n' | '\r' => {
                    flush(&mut token, &mut rewritten, &mut changed);
                    rewritten.push(ch);
                }
                _ => token.push(ch),
            }
        }
        flush(&mut token, &mut rewritten, &mut changed);
        out.push(if changed { rewritten } else { arg.clone() });
    }
    out
}

fn document_in_root(root: Option<&Path>, question: &str) -> Option<(PathBuf, String)> {
    if let Some(found) = document_in_question(question) {
        return Some(found);
    }
    let root = root?;
    for token in question.split_whitespace() {
        let token = token.trim_matches(|ch: char| {
            !ch.is_ascii_alphanumeric() && !matches!(ch, '/' | '.' | '_' | '-')
        });
        if token.is_empty() {
            continue;
        }
        let path = root.join(token);
        if path.is_file() && is_document_file(&path) {
            let cleaned = rheo_effect::request::strip_named_target(question, |bare| bare == token);
            return Some((path, cleaned));
        }
    }
    None
}

pub(crate) fn document_in_question(question: &str) -> Option<(PathBuf, String)> {
    marked_document(question).or_else(|| bare_document(question))
}

/// Every document named in the prompt, and the question with all of them
/// removed. A comparison names two or more (`How does @a.md differ from
/// @b.md?`); the first is the profile document, the rest are the scope.
pub(crate) fn documents_in_question(question: &str) -> (Vec<PathBuf>, String) {
    let mut paths = Vec::new();
    let mut rest = question.to_string();
    while paths.len() < 16 {
        let Some((path, cleaned)) = document_in_question(&rest) else {
            break;
        };
        paths.push(path);
        if cleaned == rest {
            break;
        }
        rest = cleaned;
    }
    (paths, rest)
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
    let before = trim_trailing_locating(before);
    let after = question[end..].trim_start_matches([' ', '\t', '"', '\'', ',', ';', ':', '.']);
    let joined = if after.starts_with(['?', '.', ',', ';', ':', '!']) {
        format!("{before}{after}")
    } else {
        format!("{before} {after}")
    };
    tidy_question(&joined)
}

/// Drop a locating preposition left dangling before a removed document
/// clause: `What is the lamp in notes.md?` -> `What is the lamp?`.
fn trim_trailing_locating(text: &str) -> &str {
    let mut out = text.trim_end();
    loop {
        let Some(at) = out.rfind(char::is_whitespace) else {
            return out;
        };
        let last = out[at..].trim_start();
        if !matches!(
            last.to_ascii_lowercase().as_str(),
            "in" | "from" | "of" | "on" | "inside"
        ) {
            return out;
        }
        let head = out[..at].trim_end();
        if head.is_empty() {
            return out;
        }
        out = head;
    }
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
    question: &str,
    source: &str,
    path: &Path,
) -> Result<(), String> {
    let source_text = fs::read_to_string(source).map_err(|error| format!("{source}: {error}"))?;
    let source_hash = format!("{:016x}", fnv1a64(source_text.as_bytes()));
    // An envelope keeps the answer at `rows[0]`; its witnesses are the rows a
    // certificate seals. The older flat shapes carried the rows directly.
    let rows = value.get("rows").and_then(|rows| rows.as_array());
    let labelled = rows.is_some_and(|rows| rows.iter().any(|row| row.get("label").is_some()));
    let answer = rows
        .and_then(|rows| rows.first())
        .filter(|row| row.get("label").and_then(|label| label.as_str()) == Some("answer"));
    let witnesses = rows
        .map(|rows| {
            rows.iter()
                .filter(|row| row.get("label").and_then(|label| label.as_str()) == Some("witness"))
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let mut cert = serde_json::json!({
        "version": 1,
        "kind": "discovery",
        "source": source,
        "source_hash": source_hash,
        "status": value.get("status").cloned().unwrap_or(serde_json::json!("unknown")),
        "question": question,
        "rows": if labelled {
            serde_json::json!(witnesses)
        } else {
            value.get("rows").cloned().unwrap_or(serde_json::json!([]))
        },
        "retries": answer
            .and_then(|row| row.get("retries"))
            .or_else(|| value.get("retries"))
            .cloned()
            .unwrap_or(serde_json::json!([])),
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
            println!(
                "{}",
                headline_for(entities, &selected, &query.role, &label, counted)
            );
        } else if counted || selected.len() > 1 {
            println!(
                "{}",
                headline_for(entities, &selected, &query.role, &label, counted)
            );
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
            println!(
                "{}",
                headline_for(entities, &selected, &query.role, &label, counted)
            );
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
        let mut envelope = refusal_envelope(
            options,
            rheo_effect::Status::Unknown,
            "no_attested_answer",
            message,
        );
        envelope.reason = message.to_string();
        emit_envelope(&envelope, options);
    } else {
        if should_observe_inline_ledger()
            && let Some((participation, _)) =
                observe_options_prompt(options, Some("no_attested_answer"))
        {
            record_answer_outcome(
                options,
                &participation,
                "unknown",
                "refusal:no_attested_answer",
            );
        }
        println!("unknown: {message}");
    }
    1
}

fn refuse(options: &Options, message: &str) -> u8 {
    if options.json {
        let envelope = refusal_envelope(
            options,
            rheo_effect::Status::Refused,
            "unsupported_request",
            message,
        );
        emit_envelope(&envelope, options);
    } else {
        if should_observe_inline_ledger()
            && let Some((participation, _)) =
                observe_options_prompt(options, Some("unsupported_request"))
        {
            record_answer_outcome(
                options,
                &participation,
                "refused",
                "refusal:unsupported_request",
            );
        }
        println!("refused: {message}");
    }
    1
}

/// A refusal before a profile answer exists is still the one envelope: no body,
/// a named code, and the reason. The target is the document when one is known.
fn refusal_envelope(
    options: &Options,
    status: rheo_effect::Status,
    code: &str,
    reason: &str,
) -> rheo_effect::Envelope {
    let target = (!options.document.is_empty()).then(|| options.document.clone());
    let source = match &target {
        Some(target) => rheo_effect::Basis::Explicit {
            target: target.clone(),
        },
        None => rheo_effect::Basis::None,
    };
    let mut envelope = rheo_effect::Envelope::rows(target, source, Vec::new());
    envelope = envelope.with_status(status);
    envelope.reason_code = code.to_string();
    envelope.reason = reason.to_string();
    envelope.next = vec!["rephrase the question or add a source".to_string()];
    if should_observe_inline_ledger()
        && let Some((participation, _)) = observe_options_prompt(options, Some(code))
    {
        envelope.next.push(format!(
            "{} latent form(s) and {} revision trigger(s) recorded in `participation`",
            participation.latent.len(),
            participation.falsifiers.len()
        ));
    }
    envelope
}

/// Convert the profile JSON tree to the envelope's one JSON type. The profile
/// path predates the envelope; this is the boundary, one function.
pub(crate) fn plugin_json(value: &Json) -> plugin_api::Json {
    match value {
        Json::Null => plugin_api::Json::Null,
        Json::Bool(value) => plugin_api::Json::Bool(*value),
        Json::Number(value) => plugin_api::Json::Number(value.clone()),
        Json::String(value) => plugin_api::Json::String(value.clone()),
        Json::Array(values) => plugin_api::Json::Array(values.iter().map(plugin_json).collect()),
        Json::Object(fields) => plugin_api::Json::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), plugin_json(value)))
                .collect(),
        ),
    }
}

fn field_string(fields: &[(String, plugin_api::Json)], key: &str) -> Option<String> {
    fields.iter().find_map(|(name, value)| match value {
        plugin_api::Json::String(text) if name == key => Some(text.clone()),
        _ => None,
    })
}

/// A profile witness becomes the reader's witness shape: `quote` is the
/// `detail`, and the row says it is a witness.
fn witness_row(value: plugin_api::Json) -> plugin_api::Json {
    let plugin_api::Json::Object(mut fields) = value else {
        return value;
    };
    let detail = fields
        .iter()
        .position(|(key, _)| key == "quote")
        .map(|at| fields.remove(at).1)
        .unwrap_or(plugin_api::Json::Null);
    let mut row = vec![
        ("label".to_string(), plugin_api::Json::string("witness")),
        ("detail".to_string(), detail),
    ];
    row.extend(fields);
    plugin_api::Json::Object(row)
}

/// The one-line answer the plain output prints above its witness table; the
/// JSON answer row and the text answer share it, so they cannot drift.
fn headline_for(
    entities: &[Entity],
    selected: &[&EventRow],
    role: &str,
    label: &str,
    counted: bool,
) -> String {
    if selected.is_empty() {
        return format!("answer: no attestation for {label}");
    }
    if counted || selected.len() > 1 {
        return format!("answer: {} {label}", selected.len());
    }
    let row = &selected[0];
    let entity = row
        .roles
        .get(role)
        .map(|id| entity_display(entities, id))
        .unwrap_or_default();
    format!("answer: {entity} — p{}", row.page)
}

fn answer_headline(answer: &Answer<'_>) -> String {
    let state_set: BTreeSet<String> = answer
        .profile
        .relations
        .iter()
        .filter(|relation| relation.state)
        .map(|relation| relation.id.clone())
        .collect();
    let first = asks_first(answer.options.question());
    let counted = answer
        .options
        .question()
        .to_lowercase()
        .contains("how many")
        && answer
            .queries
            .iter()
            .filter(|query| matches!(query, Query::Relation(_)))
            .count()
            == 1
        && !answer
            .queries
            .iter()
            .any(|query| matches!(query, Query::Entities));
    let mut lines = Vec::new();
    for query in answer.queries {
        let Query::Relation(query) = query else {
            continue;
        };
        let (selected, _) = narrow_first(
            selected_query(
                answer.event_rows,
                answer.later_rows,
                query,
                answer.scope,
                answer.options.as_of,
                &state_set,
            ),
            first,
        );
        let label = relation_label(answer.profile, &query.relation).to_lowercase();
        lines.push(headline_for(
            answer.entities,
            &selected,
            &query.role,
            &label,
            counted,
        ));
    }
    lines.join("\n")
}

fn print_json(answer: &Answer<'_>) {
    print_why(answer);
    let target = answer.options.document.clone();
    let source = rheo_effect::Basis::Explicit {
        target: target.clone(),
    };
    if !answer.proof.ok() {
        // A refusal names its evidence: the failed proof is a checkable row,
        // not a second error object beside the envelope.
        let mut row = vec![
            ("label".to_string(), plugin_api::Json::string("failure")),
            (
                "detail".to_string(),
                plugin_api::Json::string("proof failed"),
            ),
        ];
        row.push(("proof".to_string(), plugin_json(&answer.proof.json())));
        let mut envelope = rheo_effect::Envelope::refused(
            Some(target),
            source.clone(),
            "unsupported_request",
            "proof failed",
            rheo_effect::Next::command("add a supporting source or ask a narrower question"),
        );
        envelope.body = rheo_effect::Body::Rows(vec![plugin_api::Json::Object(row)]);
        emit_envelope(&envelope, answer.options);
        return;
    }
    if let Some(reason) = answer.support_gate() {
        let refused = reason == "support failed";
        let code = if refused {
            "unsupported_request"
        } else {
            "no_attested_answer"
        };
        let mut row = vec![
            ("label".to_string(), plugin_api::Json::string("failure")),
            ("detail".to_string(), plugin_api::Json::string(reason)),
        ];
        row.push((
            "support".to_string(),
            plugin_json(&answer.support_summary.json()),
        ));
        let mut envelope = rheo_effect::Envelope::refused(
            Some(target),
            source.clone(),
            code,
            reason,
            rheo_effect::Next::command("add a source or rephrase the question"),
        );
        envelope.body = rheo_effect::Body::Rows(vec![plugin_api::Json::Object(row)]);
        if !refused {
            envelope = envelope.with_status(rheo_effect::Status::Unknown);
        }
        emit_envelope(&envelope, answer.options);
        return;
    }
    // The answer is one row and its witnesses follow: the envelope contract.
    let plugin_api::Json::Object(mut fields) = plugin_json(&answer_json(answer)) else {
        unreachable!("the profile answer is an object");
    };
    let witnesses = fields
        .iter()
        .position(|(key, _)| key == "rows")
        .and_then(|at| match fields.remove(at).1 {
            plugin_api::Json::Array(rows) => Some(rows),
            _ => None,
        })
        .unwrap_or_default()
        .into_iter()
        .map(witness_row)
        .collect::<Vec<_>>();
    let reason_code =
        field_string(&fields, "reason_code").unwrap_or_else(|| "answered".to_string());
    let reason = field_string(&fields, "reason").unwrap_or_default();
    fields.retain(|(key, _)| !matches!(key.as_str(), "document" | "question" | "status"));
    let mut row = vec![
        ("label".to_string(), plugin_api::Json::string("answer")),
        (
            "detail".to_string(),
            plugin_api::Json::string(answer_headline(answer)),
        ),
    ];
    row.extend(fields);
    let mut rows = vec![plugin_api::Json::Object(row)];
    rows.extend(witnesses);
    let mut envelope = rheo_effect::Envelope::rows(Some(target), source.clone(), rows);
    envelope = envelope.with_status(match answer.outcome() {
        "answered" => rheo_effect::Status::Ok,
        "unknown" => rheo_effect::Status::Unknown,
        _ => rheo_effect::Status::Refused,
    });
    envelope.reason_code = reason_code;
    envelope.reason = reason;
    if envelope.status() != rheo_effect::Status::Ok {
        envelope.next = vec!["rephrase the question or add a source".to_string()];
    }
    emit_envelope(&envelope, answer.options);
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
        let dir =
            rheo_host::test_support::temp_crate(&format!("ask-{label}"), &[("doc.txt", "text")]);
        dir.join("doc.txt").display().to_string()
    }

    #[test]
    fn a_quoted_prompt_splits_its_leading_target() {
        let dir = rheo_host::test_support::temp_crate("ask-leading", &[]);
        let prompt = vec![format!("{} what is here?", dir.display())];
        let split = super::leading_target_positionals(&prompt);
        assert_eq!(split.len(), 2, "{split:?}");
        assert_eq!(split[1], "what is here?");
        let prose = vec!["what is here?".to_string()];
        assert_eq!(super::leading_target_positionals(&prose), prose);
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
        let dir = rheo_host::test_support::temp_crate("docq", &[("My Book.txt", "text")]);
        let book = dir.join("My Book.txt");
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
    fn a_named_document_clause_leaves_no_dangling_preposition() {
        let dir =
            rheo_host::test_support::temp_crate("ask-lamp", &[("notes.md", "The lamp is lit.\n")]);
        let notes = dir.join("notes.md");
        let question = format!("What is the lamp in {}?", notes.display());
        let (path, cleaned) = document_in_question(&question).expect("document");
        assert_eq!(path, notes);
        assert_eq!(cleaned, "What is the lamp?");
        let options = parse_options(std::slice::from_ref(&question)).expect("options");
        assert_eq!(options.document, notes.display().to_string());
        assert_eq!(options.questions, vec!["What is the lamp?"]);
        let _ = fs::remove_dir_all(&dir);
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
    #[test]
    fn a_value_flag_keeps_its_argument() {
        let parsed = parse_options(&[
            "book.txt".to_string(),
            "--pages".to_string(),
            "1-2".to_string(),
        ])
        .expect("parsed");
        assert_eq!(parsed.pages.as_deref(), Some("1-2"));
    }

    #[test]
    fn every_folded_number_flag_binds_its_argument() {
        let book = temp_document("number");
        let args: Vec<String> = [
            book.as_str(),
            "-p",
            "who died?",
            "--limit",
            "5",
            "--through-page",
            "3",
            "--as-of",
            "2",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        let parsed = parse_options(&args).expect("parsed");
        assert_eq!(parsed.limit, Some(5));
        assert_eq!(parsed.through_page, Some(3));
        assert_eq!(parsed.as_of, Some(2));
        assert_eq!(parsed.questions, vec!["who died?"]);
        let _ = fs::remove_file(&book);
    }

    #[test]
    fn a_number_flag_value_cannot_be_another_flag() {
        let args: Vec<String> = ["book.txt", "--limit", "--through-page", "3"]
            .into_iter()
            .map(str::to_string)
            .collect();
        assert!(
            parse_options(&args).is_err(),
            "`--limit` must consume the next token as its value"
        );
    }

    #[test]
    fn a_zero_number_is_refused() {
        let args: Vec<String> = ["book.txt", "--limit", "0"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let error = match parse_options(&args) {
            Ok(_) => panic!("expected a refusal"),
            Err(error) => error,
        };
        assert_eq!(error, "`--limit` requires a positive number");
    }

    #[test]
    fn a_bare_document_is_rewritten_under_root() {
        let dir = rheo_host::test_support::temp_crate("doc-abs", &[("notes.txt", "x")]);
        let args: Vec<String> = ["--root", dir.to_str().unwrap(), "what does notes.txt say?"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let rewritten = absolutize_documents(&args);
        assert!(
            rewritten[2].contains(&dir.join("notes.txt").display().to_string()),
            "{rewritten:?}"
        );
        // A filename mentioned in the question but not present at root stays
        // verbatim; it must not become a synthetic absolute path.
        let args: Vec<String> = [
            "--root",
            dir.to_str().unwrap(),
            "does observed_level.rs avoid colour heuristics?",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        let rewritten = absolutize_documents(&args);
        assert_eq!(
            rewritten[2],
            "does observed_level.rs avoid colour heuristics?"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bare_document_resolves_under_root() {
        let dir = rheo_host::test_support::temp_crate("doc-root", &[("notes.txt", "x")]);
        assert!(
            document_in_root(Some(&dir), "what does notes.txt say about the treaty?").is_some(),
            "notes.txt under root"
        );
        assert!(document_in_root(Some(&dir), "what does other.txt say?").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
