//! Document event/claim graph: patterns + roster-bound roles.
//!
//! The graph is candidate-first. An event is admitted only when both roles
//! resolve to admitted entities and the sentence is not speculative.

use crate::cues;
use crate::index::{self, IndexReport};
use crate::ledger::{clean, decode_cell, encode_cell, escape, manifest, parse_hash, slug, tsv};
use crate::patterns;
use crate::prose_filters::{is_code_like, is_meta_discourse, is_page_furniture};
use crate::review;
use crate::wordnet::WordNet;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventRow {
    pub id: String,
    pub kind: String,
    pub page: usize,
    pub sentence: String,
    pub roles: BTreeMap<String, String>,
    pub voice: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimRow {
    pub id: String,
    pub pattern: String,
    pub subject: String,
    pub verb: String,
    pub object: String,
    pub page: usize,
    /// The source sentence, the claim's provenance parent.
    pub sentence: String,
    /// The clause the claim was read from; equal to `sentence` for a
    /// single-clause sentence. A claim's identity is the clause.
    pub clause: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphReport {
    pub document_hash: u64,
    pub events: Vec<EventRow>,
    pub claims: Vec<ClaimRow>,
}

impl GraphReport {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let manifest = manifest(dir.join("graph.manifest.tsv"))?;
        if manifest.get("version").map(String::as_str) != Some("graph-v2") {
            return Err("graph version: a pre-v2 ledger is rebuilt".to_string());
        }
        let document_hash = parse_hash(&manifest, "hash")?;
        let mut events = Vec::new();
        for (index, line) in tsv(dir.join("events.tsv"))?.into_iter().enumerate() {
            if line.len() != 7 {
                return Err(format!("events.tsv:{}: expected 7 columns", index + 1));
            }
            let mut roles = BTreeMap::new();
            if !line[5].is_empty() {
                for pair in line[5].split(',') {
                    let Some((role, entity)) = pair.split_once('=') else {
                        return Err(format!("events.tsv:{}: invalid role binding", index + 1));
                    };
                    roles.insert(decode_cell(role), decode_cell(entity));
                }
            }
            events.push(EventRow {
                id: decode_cell(&line[0]),
                kind: decode_cell(&line[1]),
                page: line[2]
                    .parse()
                    .map_err(|_| format!("events.tsv:{}: invalid page", index + 1))?,
                voice: decode_cell(&line[3]),
                status: decode_cell(&line[4]),
                roles,
                sentence: decode_cell(&line[6]),
            });
        }
        let mut claims = Vec::new();
        for (index, line) in tsv(dir.join("claims.tsv"))?.into_iter().enumerate() {
            if line.len() != 8 && line.len() != 9 {
                return Err(format!("claims.tsv:{}: expected 8 or 9 columns", index + 1));
            }
            claims.push(ClaimRow {
                id: decode_cell(&line[0]),
                pattern: decode_cell(&line[1]),
                subject: decode_cell(&line[2]),
                verb: decode_cell(&line[3]),
                object: decode_cell(&line[4]),
                page: line[5]
                    .parse()
                    .map_err(|_| format!("claims.tsv:{}: invalid page", index + 1))?,
                status: decode_cell(&line[6]),
                sentence: decode_cell(&line[7]),
                // A pre-clause ledger has no ninth column; its sentence is the
                // claim's only span.
                clause: decode_cell(line.get(8).unwrap_or(&line[7])),
            });
        }
        Ok(Self {
            document_hash,
            events,
            claims,
        })
    }

    /// A view restricted to a page range. Events and claims outside it are
    /// absent, so a scoped query cannot cite them.
    pub fn within(&self, start: usize, end: usize) -> Self {
        Self {
            document_hash: self.document_hash,
            events: self
                .events
                .iter()
                .filter(|event| event.page >= start && event.page <= end)
                .cloned()
                .collect(),
            claims: self
                .claims
                .iter()
                .filter(|claim| claim.page >= start && claim.page <= end)
                .cloned()
                .collect(),
        }
    }

    pub fn admitted(&self) -> impl Iterator<Item = &EventRow> {
        self.events
            .iter()
            .filter(|event| event.status == "admitted")
    }

    pub fn write(&self, dir: &Path) -> Result<(), String> {
        fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        fs::write(
            dir.join("graph.manifest.tsv"),
            format!(
                "# key\tvalue\nhash\t{:016x}\nversion\tgraph-v2\nevents\t{}\nclaims\t{}\n",
                self.document_hash,
                self.events.len(),
                self.claims.len()
            ),
        )
        .map_err(|error| error.to_string())?;

        let mut events = String::from("# id\tkind\tpage\tvoice\tstatus\troles\tquote\n");
        let mut roles = String::from("# event\trole\tentity\n");
        for event in &self.events {
            let role_text = event
                .roles
                .iter()
                .map(|(role, entity)| format!("{role}={entity}"))
                .collect::<Vec<_>>()
                .join(",");
            events.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                encode_cell(&event.id),
                encode_cell(&event.kind),
                event.page,
                encode_cell(&event.voice),
                encode_cell(&event.status),
                encode_cell(&role_text),
                encode_cell(&event.sentence)
            ));
            for (role, entity) in &event.roles {
                roles.push_str(&format!("{}\t{}\t{}\n", event.id, role, entity));
            }
        }
        fs::write(dir.join("events.tsv"), events).map_err(|error| error.to_string())?;
        fs::write(dir.join("roles.tsv"), roles).map_err(|error| error.to_string())?;

        let mut claims =
            String::from("# id\tpattern\tsubject\tverb\tobject\tpage\tstatus\tquote\tclause\n");
        for claim in &self.claims {
            claims.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                encode_cell(&claim.id),
                encode_cell(&claim.pattern),
                encode_cell(&claim.subject),
                encode_cell(&claim.verb),
                encode_cell(&claim.object),
                claim.page,
                encode_cell(&claim.status),
                encode_cell(&claim.sentence),
                encode_cell(&claim.clause)
            ));
        }
        fs::write(dir.join("claims.tsv"), claims).map_err(|error| error.to_string())?;

        let mut candidates = String::from(
            "# id	type	kind	page	quote
",
        );
        for event in self
            .events
            .iter()
            .filter(|event| event.status == "candidate")
        {
            candidates.push_str(&format!(
                "{}\tevent\t{}\t{}\t{}\n",
                event.id,
                event.kind,
                event.page,
                clean(&event.sentence)
            ));
        }
        for claim in self
            .claims
            .iter()
            .filter(|claim| claim.status == "candidate")
        {
            candidates.push_str(&format!(
                "{}\tclaim\t{}\t{}\t{}\n",
                claim.id,
                claim.pattern,
                claim.page,
                clean(&claim.sentence)
            ));
        }
        fs::write(dir.join("candidates.tsv"), candidates).map_err(|error| error.to_string())?;

        fs::write(dir.join("graph.rhl"), self.to_program()).map_err(|error| error.to_string())
    }

    /// The same ground program `write` stores as `graph.rhl`, without touching
    /// the filesystem. The reasoner branch bridge consumes this.
    pub fn to_program(&self) -> String {
        let mut graph = String::from(
            "sort entity.\nsort event.\nsort kind.\nsort role.\nsort count.\nsort value.\n\
             pred event(event).\npred event_kind(event, kind).\n\
             pred event_page(event, count).\npred event_order(event, count).\n\
             pred event_quote(event, value).\n\
             pred event_role(event, role, entity).\npred coverage(kind, count).\n",
        );
        let admitted: Vec<&EventRow> = self.admitted().collect();
        for event in &admitted {
            graph.push_str(&format!(
                "fact @src(\"graph:p{}\") event({}).\n",
                event.page, event.id
            ));
            graph.push_str(&format!(
                "fact @src(\"graph:p{}\") event_kind({}, {}).\n",
                event.page, event.id, event.kind
            ));
            graph.push_str(&format!(
                "fact @src(\"graph:p{}\") event_page({}, \"{}\").\n",
                event.page, event.id, event.page
            ));
            graph.push_str(&format!(
                "fact @src(\"graph:p{}\") event_order({}, \"{}\").\n",
                event.page, event.id, event.page
            ));
            graph.push_str(&format!(
                "fact @src(\"graph:p{}\") event_quote({}, \"{}\").\n",
                event.page,
                event.id,
                escape(&clean(&event.sentence))
            ));
            for (role, entity) in &event.roles {
                graph.push_str(&format!(
                    "fact @src(\"graph:p{}\") event_role({}, {}, {}).\n",
                    event.page, event.id, role, entity
                ));
            }
        }
        graph.push_str(&format!(
            "fact @src(\"graph:doc\") coverage(event, \"{}\").\n",
            admitted.len()
        ));
        graph
    }

    pub fn summary(&self) -> String {
        let admitted = self.admitted().count();
        format!(
            "graph: events={} admitted={} candidates={} claims={}",
            self.events.len(),
            admitted,
            self.events.len() - admitted,
            self.claims.len()
        )
    }
}

pub fn build(text: &str, index: &IndexReport, wordnet: &WordNet) -> GraphReport {
    let mut roster: BTreeMap<String, String> = BTreeMap::new();
    for entity in index.admitted() {
        roster.insert(index::normalize(&entity.id), entity.id.clone());
        roster.insert(index::normalize(&entity.display), entity.id.clone());
        for alias in &entity.aliases {
            roster.insert(index::normalize(alias), entity.id.clone());
        }
    }
    // A unique short name resolves the role surface to the admitted whole:
    // `Mipham` in `Mipham summarizes ...` binds `mipham_namgyal`. A title or a
    // modifier of a longer concept is not in the map.
    for (token, id) in crate::query::clause::short_name_map(index) {
        roster.insert(index::normalize(&token), id);
    }
    let mut verbs: BTreeSet<String> = wordnet.verb_forms().clone();
    for lemma in wordnet.verb_lemmas() {
        for form in cues::forms(lemma) {
            verbs.insert(form);
        }
    }
    // An event may be one of several serial predicates in a sentence, so the
    // event projection keeps the full parse set. A claim has one matrix verb
    // per clause, so the claim projection uses the noun-aware selector.
    let profile = std::env::var_os("RHEO_PROFILE").is_some();
    let stage = std::time::Instant::now();
    let examples = example_sentences(text);
    if profile {
        eprintln!(
            "profile graph examples: {:?} ({} sentences)",
            stage.elapsed(),
            examples.len()
        );
    }
    let stage = std::time::Instant::now();
    let event_parses = patterns::parse_text(text, &verbs);
    if profile {
        eprintln!(
            "profile graph event_parse: {:?} ({} parses)",
            stage.elapsed(),
            event_parses.len()
        );
    }
    let stage = std::time::Instant::now();
    let proposals = review::propose(&event_parses, wordnet, &roster);
    if profile {
        eprintln!(
            "profile graph propose: {:?} ({} proposals)",
            stage.elapsed(),
            proposals.len()
        );
    }
    let stage = std::time::Instant::now();
    let parses = patterns::parse_text_with_wordnet(text, &verbs, wordnet);
    if profile {
        eprintln!(
            "profile graph claim_parse: {:?} ({} parses)",
            stage.elapsed(),
            parses.len()
        );
    }
    let stage = std::time::Instant::now();
    // A predicate is schema-defined (`0002`). `RHEO_KINDS=a,b` extends the
    // declared set for a document that needs a domain verb; it never restores
    // the whole WordNet inventory.
    let mut allowed = crate::schema::default_kinds();
    if let Ok(list) = std::env::var("RHEO_KINDS") {
        for kind in list.split(',') {
            let kind = kind.trim();
            if !kind.is_empty() {
                allowed.insert(kind.to_string());
            }
        }
    }

    let mut events = Vec::new();
    for proposal in proposals {
        if !allowed.contains(&proposal.relation) || is_code_like(&proposal.sentence) {
            continue;
        }
        let speculative = speculative_event(&proposal.sentence, &proposal.verb)
            || proposal
                .roles
                .get("tier")
                .is_some_and(|tier| tier == "candidate")
            || examples.contains(&(proposal.page, proposal.sentence.clone()));
        let id = event_id(
            &proposal.relation,
            proposal.page,
            &proposal.sentence,
            &proposal.roles,
        );
        events.push(EventRow {
            id,
            kind: proposal.relation,
            page: proposal.page,
            sentence: proposal.sentence,
            roles: proposal.roles,
            voice: proposal.voice,
            status: if speculative { "candidate" } else { "admitted" }.to_string(),
        });
    }
    if profile {
        eprintln!("profile graph events: {:?}", stage.elapsed());
    }
    events.sort_by(|left, right| {
        left.page
            .cmp(&right.page)
            .then_with(|| left.kind.cmp(&right.kind))
            .then_with(|| left.id.cmp(&right.id))
    });

    let mut admitted_sentences: BTreeSet<(usize, String)> = BTreeSet::new();
    let mut active_counts: BTreeMap<(usize, String), usize> = BTreeMap::new();
    for parse in &parses {
        let key = (parse.page, parse.sentence.clone());
        if matches!(
            parse.pattern.as_str(),
            "definition"
                | "instance"
                | "property"
                | "value"
                | "state"
                | "requires"
                | "depends_on"
                | "has"
                | "negative_definition"
                | "particular_definition"
                | "particular_negative"
                | "dictionary_definition"
                | "rule"
        ) {
            admitted_sentences.insert(key.clone());
        }
        if parse.pattern == "relation_active" {
            *active_counts.entry(key.clone()).or_default() += 1;
        }
    }
    let mut claims = Vec::new();
    for (index, parse) in parses.iter().enumerate() {
        let admitted_shape = matches!(
            parse.pattern.as_str(),
            "definition"
                | "instance"
                | "property"
                | "value"
                | "state"
                | "requires"
                | "depends_on"
                | "has"
                | "negative_definition"
                | "particular_definition"
                | "particular_negative"
                | "dictionary_definition"
                | "rule"
        );
        let key = (parse.page, parse.sentence.clone());
        let active_rule = !admitted_shape
            && is_active_rule(parse)
            && (active_counts.get(&key) == Some(&1) || backticked_subject(parse))
            && !admitted_sentences.contains(&key);
        if (!admitted_shape && !active_rule)
            || (parse.negative
                && parse.pattern != "rule"
                && parse.pattern != "negative_definition"
                && parse.pattern != "particular_negative")
        {
            continue;
        }
        let pattern = if admitted_shape {
            parse.pattern.clone()
        } else {
            "rule".to_string()
        };
        claims.push(ClaimRow {
            id: format!("c_{}", index + 1),
            pattern,
            subject: parse.subject.clone(),
            verb: parse.verb.clone(),
            object: parse.object.clone(),
            page: parse.page,
            sentence: parse.sentence.clone(),
            clause: parse.clause.clone(),
            status: if parse
                .roles
                .get("tier")
                .is_some_and(|tier| tier == "candidate")
                || (speculative(&parse.sentence, wordnet)
                    && !parse.roles.contains_key("reduction"))
                || examples.contains(&(parse.page, parse.sentence.clone()))
            {
                "candidate"
            } else {
                "admitted"
            }
            .to_string(),
        });
    }

    GraphReport {
        document_hash: index.document_hash,
        events,
        claims,
    }
}

/// A command subject is a code-like token: it is backticked in the source and
/// has no determiner (`serve stop`, not `the bug reports`). Only such a clause
/// may be admitted alongside other active clauses in one sentence.
fn backticked_subject(parse: &patterns::PatternParse) -> bool {
    let subject = parse.subject.trim();
    if subject.is_empty() {
        return false;
    }
    parse
        .sentence
        .to_lowercase()
        .contains(&format!("`{}`", subject.to_lowercase()))
}

/// A short active relation is a claim only when it is the sentence's single
/// active parse, the sentence has no admitted shape, and the sentence is not
/// page furniture or meta-discourse. The filters are shared with compaction.
/// A coordinated subject is a composition, not a longer name: `An arm, a
/// body, and a crowd` is three noun-phrase conjuncts, each short enough to
/// type. The rule admits only 2–4 conjuncts, each ≤4 words, none deictic —
/// the same constraints a single subject must meet.
fn coordinated_subject(subject: &str) -> Option<Vec<String>> {
    let normalized = subject.replace(", and ", ", ").replace(" and ", ", ");
    let parts: Vec<&str> = normalized
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 2 || parts.len() > 4 {
        return None;
    }
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        if part.split_whitespace().count() > 4 {
            return None;
        }
        if !part
            .chars()
            .any(|ch| ch.is_alphabetic() && ch.is_ascii_lowercase())
        {
            return None;
        }
        let first = part.split_whitespace().next().unwrap_or("").to_lowercase();
        if matches!(
            first.as_str(),
            "we" | "we'll"
                | "we've"
                | "we're"
                | "you"
                | "i"
                | "this"
                | "that"
                | "there"
                | "they"
                | "these"
                | "those"
                | "it"
        ) {
            return None;
        }
        out.push(part.to_string());
    }
    Some(out)
}

fn is_active_rule(parse: &patterns::PatternParse) -> bool {
    if parse.pattern != "relation_active"
        || parse.subject.trim().is_empty()
        || parse.object.trim().is_empty()
    {
        return false;
    }
    let words = parse.subject.split_whitespace().count();
    if words > 4 && coordinated_subject(&parse.subject).is_none() {
        return false;
    }
    if !parse
        .subject
        .chars()
        .any(|ch| ch.is_alphabetic() && ch.is_ascii_lowercase())
    {
        return false;
    }
    let first = parse
        .subject
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase();
    if matches!(
        first.as_str(),
        "we" | "we'll"
            | "we've"
            | "we're"
            | "you"
            | "i"
            | "this"
            | "that"
            | "there"
            | "they"
            | "these"
            | "those"
            | "it"
    ) && !rheo_reason::spec::is_conclusion(&parse.clause)
    {
        // A deictic subject is not a universal rule, but a **marked
        // conclusion** (`Therefore, I need oxygen`) is a stated instance.
        return false;
    }
    if is_page_furniture(&parse.sentence)
        || is_meta_discourse(&parse.sentence)
        // A table row is data, not a clause (its columns are layout). A
        // coordinated-looking row is still a row.
        || crate::ops::has_table_layout(&parse.sentence)
    {
        return false;
    }
    !matches!(
        parse.verb.as_str(),
        "be" | "have" | "do" | "say" | "see" | "make" | "get"
    )
}

#[cfg(test)]
mod coordinated_tests {
    use super::*;
    use crate::patterns::PatternParse;

    fn parse(subject: &str, object: &str) -> PatternParse {
        PatternParse {
            page: 0,
            sentence: format!("{subject} admits {object}."),
            clause: String::new(),
            pattern: "relation_active".to_string(),
            subject: subject.to_string(),
            verb: "admits".to_string(),
            object: object.to_string(),
            negative: false,
            roles: BTreeMap::new(),
        }
    }

    #[test]
    fn a_coordinated_subject_is_typed_conjunct_by_conjunct() {
        assert!(is_active_rule(&parse(
            "An arm, a body, and a crowd",
            "different useful descriptions"
        )));
        // One deictic conjunct refuses the whole composition.
        assert!(!is_active_rule(&parse(
            "An arm, a body, and it",
            "different useful descriptions"
        )));
        // A conjunct longer than four words refuses it.
        assert!(!is_active_rule(&parse(
            "An arm, a body, and a crowd of very many people",
            "different useful descriptions"
        )));
        // A single long subject is still refused.
        assert!(!is_active_rule(&parse(
            "the crowd of very many people",
            "different useful descriptions"
        )));
    }
}

fn event_id(kind: &str, page: usize, sentence: &str, roles: &BTreeMap<String, String>) -> String {
    let mut hash = 1469598103934665603u64;
    let mut feed = |text: &str| {
        for byte in text.bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(1099511628211);
        }
    };
    feed(kind);
    feed("|");
    feed(&page.to_string());
    feed("|");
    feed(sentence);
    for (role, entity) in roles {
        feed("|");
        feed(role);
        feed("=");
        feed(entity);
    }
    format!("e_{}_{hash:016x}", slug(kind))
}

/// Cues that make the described event hypothetical: the text does not assert
/// that it happened. The event path keeps the full modal set.
const MODAL_CUES: &[&str] = &[
    "if", "would", "could", "might", "will", "shall", "i'll", "we'll", "you'll", "he'll", "she'll",
    "they'll", "it'll", "going to", "must", "should", "perhaps", "maybe",
];

/// A claim's hedge is epistemic, not deontic. `must`/`shall`/`should` state a
/// requirement (a distinction), so they are admitted; `would`/`could`/`might`/
/// `perhaps` keep a claim tentative. The event path still treats a modal event
/// as hypothetical (`speculative_event`), because a requirement is not an
/// observed event.
const CLAIM_MODAL_CUES: &[&str] = &[
    "if", "would", "could", "might", "will", "i'll", "we'll", "you'll", "he'll", "she'll",
    "they'll", "it'll", "going to", "perhaps", "maybe",
];

/// Cues that make a claim reported or thought rather than asserted. The event
/// of reporting is observed; the content is the candidate.
const REPORTED_CUES: &[&str] = &[
    "expect",
    "plan",
    "intend",
    "desire",
    "want",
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

fn has_cue(sentence: &str, wordnet: &WordNet, cues: &[&str]) -> bool {
    let tokens: Vec<String> = crate::reader::tokenize(sentence);
    let lemmas: Vec<String> = tokens
        .iter()
        .map(|token| wordnet.lemmatize(token))
        .collect();
    let has_word = |cue: &str| {
        tokens.iter().any(|token| token == cue) || lemmas.iter().any(|lemma| lemma == cue)
    };
    let has_phrase = |phrase: &str| {
        let words: Vec<&str> = phrase.split_whitespace().collect();
        !words.is_empty()
            && tokens
                .windows(words.len())
                .any(|window| window.iter().zip(&words).all(|(token, word)| token == word))
    };
    cues.iter().any(|cue| {
        if cue.contains(' ') {
            has_phrase(cue)
        } else {
            has_word(cue)
        }
    })
}

/// A claim is truth-apt: an epistemic hedge, a reported, or thought frame
/// makes it a candidate. A deontic modal (`must`/`shall`/`should`) is a
/// requirement, not a hedge, so it is admitted. The match is whole-word/lemma,
/// so `plants` is not `plan`.
pub(crate) fn speculative(sentence: &str, wordnet: &WordNet) -> bool {
    has_cue(sentence, wordnet, CLAIM_MODAL_CUES) || has_cue(sentence, wordnet, REPORTED_CUES)
}

/// The event projection keeps the modal law: a modal that precedes the event
/// verb makes that event hypothetical; a modal in an embedded complement after
/// the verb (`told Alia that his strength would contain`) does not.
/// A paragraph whose first sentence is an example heading (`Invalid example`,
/// `Valid example`, `Example 18`, `For example`) is a pedagogical example: its
/// claims are shown, not asserted, and are candidates, not premises.
fn example_sentences(text: &str) -> BTreeSet<(usize, String)> {
    let mut out = BTreeSet::new();
    for page in crate::reader::pages(text) {
        // A heading owns the example block. `Here is an example:` and
        // `Recall this one:` mark the following premise/label paragraphs;
        // `Ten Examples of ...` marks the rest of the page (a list of
        // examples), because the list items are not labelled individually.
        let mut in_example = false;
        let mut list_examples = false;
        for paragraph in page.text.split("\n\n") {
            let sentences = crate::reader::sentences(paragraph);
            let Some(first) = sentences.first() else {
                continue;
            };
            let first = first.trim().to_lowercase();
            // A cue can close a paragraph (`... Recall this one:`) and own the
            // next label block; the first sentence alone is not enough.
            let tail = sentences
                .last()
                .map(|sentence| sentence.trim().to_lowercase())
                .unwrap_or_default();
            let list = first.contains("examples") && !first.ends_with('.');
            let heading = first.starts_with("example")
                || first.starts_with("invalid example")
                || first.starts_with("valid example")
                || first.starts_with("examples for practice")
                || (first.starts_with("for example") && first.ends_with(':'))
                || first.starts_with("for example,")
                || first.starts_with("for instance,")
                || first.starts_with("suppose")
                || first.starts_with("here is an example")
                || first.starts_with("recall")
                || first.ends_with("example:")
                || tail.ends_with("example:")
                || tail.ends_with("recall this one:");
            let labeled = first.starts_with("premise")
                || first.starts_with("conclusion")
                || first.starts_with("therefore")
                || first.starts_with("thus")
                || first.starts_with("hence")
                || first.chars().next().is_some_and(|ch| ch.is_ascii_digit());
            if list {
                in_example = true;
                list_examples = true;
            } else if heading {
                in_example = true;
                list_examples = false;
            } else if !list_examples && !(in_example && labeled) {
                in_example = false;
            }
            if in_example {
                for sentence in &sentences {
                    out.insert((page.number, sentence.clone()));
                }
            }
        }
    }
    out
}

pub(crate) fn speculative_event(sentence: &str, verb: &str) -> bool {
    let tokens: Vec<String> = crate::reader::tokenize(sentence);
    let Some(verb_at) = tokens.iter().position(|token| token == verb) else {
        return false;
    };
    let before = &tokens[..verb_at];
    before
        .iter()
        .any(|token| MODAL_CUES.contains(&token.as_str()))
        || before
            .windows(2)
            .any(|window| window[0] == "going" && window[1] == "to")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::Roster;

    #[test]
    fn a_multiline_graph_round_trips() {
        let graph = GraphReport {
            document_hash: 7,
            events: vec![EventRow {
                id: "e1".to_string(),
                kind: "action".to_string(),
                page: 1,
                sentence: "a\nb\tc".to_string(),
                roles: BTreeMap::from([("agent".to_string(), "a b".to_string())]),
                voice: "active".to_string(),
                status: "admitted".to_string(),
            }],
            claims: vec![ClaimRow {
                id: "c1".to_string(),
                pattern: "definition".to_string(),
                subject: "a\tb".to_string(),
                verb: "is".to_string(),
                object: "c\nd".to_string(),
                page: 1,
                sentence: "a\nb is c".to_string(),
                clause: "a\tb is c".to_string(),
                status: "admitted".to_string(),
            }],
        };
        let dir = std::env::temp_dir().join(format!("rheo-graph-rt-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        graph.write(&dir).expect("write");
        let loaded = GraphReport::load(&dir).expect("load");
        assert_eq!(loaded, graph);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn graph_binds_roster_roles() {
        let text =
            "=== page 1 ===\nStilgar had killed Agarves.\nAlia was possessed by Baron Harkonnen.\n";
        let roster = "stilgar\tStilgar\tStilgar\nagarves\tAgarves\tAgarves\nalia\tAlia\tAlia\nbaron_harkonnen\tBaron Harkonnen\tBaron Harkonnen|Baron\n";
        let dir = std::env::temp_dir().join(format!("rheo-graph-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp");
        fs::write(dir.join("characters.tsv"), roster).expect("roster");
        let roster = Roster::load(&dir.join("characters.tsv")).expect("roster");
        let index = crate::index::build(text, Some(&roster));
        let wordnet_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../training/lexicons/wordnet-3.1/dict");
        if !wordnet_dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet = WordNet::load(&wordnet_dir).expect("wordnet");
        let graph = build(text, &index, &wordnet);
        let kill = graph
            .events
            .iter()
            .find(|event| event.kind == "kill")
            .expect("kill event");
        assert_eq!(kill.roles.get("agent").map(String::as_str), Some("stilgar"));
        assert_eq!(
            kill.roles.get("patient").map(String::as_str),
            Some("agarves")
        );
        let possess = graph
            .events
            .iter()
            .find(|event| event.kind == "possess")
            .expect("possess event");
        assert_eq!(
            possess.roles.get("agent").map(String::as_str),
            Some("baron_harkonnen")
        );
        assert_eq!(
            possess.roles.get("patient").map(String::as_str),
            Some("alia")
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn speculative_matches_words_not_substrings() {
        let wordnet_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../training/lexicons/wordnet-3.1/dict");
        if !wordnet_dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet = WordNet::load(&wordnet_dir).expect("wordnet");
        for sentence in [
            "Plants are organisms.",
            "The division is clear.",
            "This is the greatest result.",
            "The planet is cold.",
        ] {
            assert!(!speculative(sentence, &wordnet), "{sentence}");
        }
        for sentence in [
            "We plan to leave.",
            "The test is valid.",
            "He thought it was true.",
        ] {
            assert!(speculative(sentence, &wordnet), "{sentence}");
        }
        for sentence in [
            "If Alpha kills Beta.",
            "Alpha could kill Beta.",
            "Alpha will kill Beta.",
        ] {
            assert!(speculative_event(sentence, "kill"), "{sentence}");
        }
        assert!(!speculative_event("Alpha killed Beta.", "killed"));
        // A modal in an embedded complement after the event verb does not gate it.
        assert!(!speculative_event(
            "She told Alia that he would leave.",
            "told"
        ));
    }

    #[test]
    fn a_deontic_modal_is_a_requirement_not_a_hedge() {
        let wordnet_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../training/lexicons/wordnet-3.1/dict");
        if !wordnet_dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet = WordNet::load(&wordnet_dir).expect("wordnet");
        // A requirement is a distinction: the text asserts it.
        for sentence in [
            "The engine must not depend on wgpu.",
            "The writer must refuse.",
            "The clause shall carry a span.",
            "The reader should refuse the clause.",
        ] {
            assert!(!speculative(sentence, &wordnet), "{sentence}");
        }
        // An epistemic hedge stays tentative.
        for sentence in [
            "This may perhaps be true.",
            "The result could be wrong.",
            "The particle might be at rest.",
        ] {
            assert!(speculative(sentence, &wordnet), "{sentence}");
        }
        // A modal *event* is still hypothetical: a requirement is not an
        // observed event.
        assert!(speculative_event(
            "The engine must depend on wgpu.",
            "depend"
        ));
    }

    #[test]
    fn an_empty_graph_summarizes_to_zero() {
        let graph = GraphReport {
            document_hash: 0,
            events: Vec::new(),
            claims: Vec::new(),
        };
        assert_eq!(
            graph.summary(),
            "graph: events=0 admitted=0 candidates=0 claims=0"
        );
    }
    #[test]
    fn an_example_heading_owns_the_following_label_block() {
        let text = "=== page 1 ===\nHere is an example:\n\nPremise 1: All dogs are snakes.\n\nPremise 2: All snakes are birds.\n\nConclusion: All dogs are birds.\n\nThis is valid.\n";
        let examples = example_sentences(text);
        assert!(
            examples
                .iter()
                .any(|(_, sentence)| sentence.contains("All dogs are snakes")),
            "{examples:?}"
        );
        assert!(
            examples
                .iter()
                .any(|(_, sentence)| sentence.contains("All dogs are birds")),
            "{examples:?}"
        );
        assert!(
            !examples
                .iter()
                .any(|(_, sentence)| sentence.contains("This is valid")),
            "{examples:?}"
        );
    }
    #[test]
    fn a_tail_cue_and_a_list_heading_own_their_example_blocks() {
        let text = "=== page 1 ===\nSome examples are categorical syllogisms. Recall this one:\n\nPremise 1:\u{a0}All cats are mammals.\n\nPremise 2: All mammals are animals.\n\nConclusion:\u{a0}All cats are animals.\n\nTen Examples of Barbara Syllogisms\n\n1. All dogs are pets.\n";
        let examples = example_sentences(text);
        for sentence in [
            "All cats are mammals",
            "All mammals are animals",
            "All cats are animals",
            "All dogs are pets",
        ] {
            assert!(
                examples.iter().any(|(_, marked)| marked.contains(sentence)),
                "missing {sentence}: {examples:?}"
            );
        }
    }
    #[test]
    fn a_comma_for_example_is_an_example_context() {
        let text = "=== page 1 ===\nFor example, a tree is a subclass of a woody plant, and a woody plant is a subclass of a plant. Thus a tree is a subclass of a plant.\n";
        let examples = example_sentences(text);
        assert!(
            examples
                .iter()
                .any(|(_, sentence)| sentence.contains("a tree is a subclass")),
            "{examples:?}"
        );
    }
}
