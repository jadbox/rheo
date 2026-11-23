//! Checked counterfactuals over the reader ledger.
//!
//! A what-if retracts attested rows and re-runs the question. The branch is the
//! base ledger minus those rows; the certificate hashes the assumption, the
//! retracted ids, and both answers. It never invents an atom: an id or a
//! prompt that names no attested event refuses.

use super::clause;
use super::reply::{Evidence, Reply, Scope};
use super::reply_with_text;
use crate::field::FieldReport;
use crate::graph::{EventRow, GraphReport};
use crate::index::IndexReport;
use crate::reader::tokenize;
use crate::wordnet::WordNet;
use std::collections::BTreeSet;
use std::fmt;

#[derive(Debug, Clone)]
pub struct AnswerView {
    pub status: &'static str,
    pub reason: Option<String>,
    pub rows: Vec<Evidence>,
}

#[derive(Debug, Clone)]
pub struct WhatIfReport {
    pub original: String,
    pub question: String,
    pub assumption: String,
    pub retracted: Vec<String>,
    pub before: AnswerView,
    pub after: AnswerView,
    pub changed: bool,
    pub certificate: String,
}

impl fmt::Display for WhatIfReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "question: {}", self.original)?;
        writeln!(formatter, "what-if: {}", self.assumption)?;
        if self.question != self.original {
            writeln!(formatter, "main: {}", self.question)?;
        }
        for id in &self.retracted {
            writeln!(formatter, "retracted: {id}")?;
        }
        writeln!(formatter, "before: {}", self.before.status)?;
        for row in &self.before.rows {
            writeln!(formatter, "  - p{} — {}", row.page, row.quote)?;
        }
        writeln!(formatter, "after: {}", self.after.status)?;
        if let Some(reason) = &self.after.reason {
            writeln!(formatter, "  {reason}")?;
        }
        for row in &self.after.rows {
            writeln!(formatter, "  - p{} — {}", row.page, row.quote)?;
        }
        writeln!(formatter, "changed: {}", self.changed)?;
        write!(formatter, "branch: {}", self.certificate)
    }
}

struct Ledger<'a> {
    index: &'a IndexReport,
    graph: &'a GraphReport,
    wordnet: &'a WordNet,
    scope: Option<Scope>,
    document: &'a str,
}

/// Explicit form: `<event-or-claim-id>=false`.
pub fn what_if_with_text(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
    scope: Option<Scope>,
    document: &str,
    assumption: &str,
) -> Result<WhatIfReport, String> {
    let (id, value) = assumption.split_once('=').ok_or_else(|| {
        "`--what-if` expects `<event-or-claim-id>=false` or a prompt with `if ... not ...`"
            .to_string()
    })?;
    if value.trim() != "false" {
        return Err(format!(
            "`{}` is not supported; only `=false` retracts a row",
            value.trim()
        ));
    }
    let id = id.trim();
    if id.is_empty() {
        return Err("`--what-if` names no row".to_string());
    }
    let ids = vec![id.to_string()];
    if !graph.events.iter().any(|event| event.id == id)
        && !graph.claims.iter().any(|claim| claim.id == id)
    {
        return Err(format!("`{id}` names no event or claim in this ledger"));
    }
    let ledger = Ledger {
        index,
        graph,
        wordnet,
        scope,
        document,
    };
    what_if_ids(question, question, &format!("{id}=false"), ids, &ledger)
}

/// Prompt form: split `If Mipham had not summarized X, who would summarize it?`
/// into an assumption and a main question, retract the attested event, and
/// answer the main question on the reduced ledger. `None` when the prompt is
/// not a counterfactual.
pub fn what_if_prompt(
    prompt: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
    scope: Option<Scope>,
    document: &str,
) -> Result<Option<WhatIfReport>, String> {
    let Some((assumption, main)) = split_counterfactual(prompt) else {
        return Ok(None);
    };
    let ledger = Ledger {
        index,
        graph,
        wordnet,
        scope,
        document,
    };
    let field = FieldReport::build(index, graph, document);
    let matches = match_events(&assumption, &main, &ledger, &field)?;
    if matches.is_empty() {
        return Err(format!("no attested event to retract for `{assumption}`"));
    }
    let ids: Vec<String> = matches.iter().map(|event| event.id.clone()).collect();
    let main = resolve_pronoun(&main, &matches, index);
    let report = what_if_ids(prompt, &main, &assumption, ids, &ledger)?;
    Ok(Some(report))
}

fn what_if_ids(
    original: &str,
    question: &str,
    assumption: &str,
    ids: Vec<String>,
    ledger: &Ledger<'_>,
) -> Result<WhatIfReport, String> {
    let graph = ledger.graph;
    let retracted: Vec<String> = ids
        .iter()
        .filter(|id| {
            graph.events.iter().any(|event| &event.id == *id)
                || graph.claims.iter().any(|claim| &claim.id == *id)
        })
        .cloned()
        .collect();
    if retracted.is_empty() {
        return Err("the assumption names no attested row".to_string());
    }
    let mut branch = graph.clone();
    let remove: BTreeSet<&str> = retracted.iter().map(String::as_str).collect();
    branch
        .events
        .retain(|event| !remove.contains(event.id.as_str()));
    branch
        .claims
        .retain(|claim| !remove.contains(claim.id.as_str()));

    let before = reply_with_text(
        question,
        ledger.index,
        graph,
        ledger.wordnet,
        ledger.scope.clone(),
        Some(ledger.document),
    )?;
    let after = reply_with_text(
        question,
        ledger.index,
        &branch,
        ledger.wordnet,
        ledger.scope.clone(),
        Some(ledger.document),
    )?;
    let before_view = view(&before);
    let after_view = view(&after);
    let changed = canonical(&before_view) != canonical(&after_view);
    let body = format!(
        "reader-what-if-v1\n{:016x}\n{assumption}\n{}\n{}\n{}",
        graph.document_hash,
        retracted.join(","),
        canonical(&before_view),
        canonical(&after_view)
    );
    let certificate = format!("{:016x}", rheo_reason::canonical::fnv1a64(body.as_bytes()));
    Ok(WhatIfReport {
        original: original.to_string(),
        question: question.to_string(),
        assumption: assumption.to_string(),
        retracted,
        before: before_view,
        after: after_view,
        changed,
        certificate,
    })
}

fn view(reply: &Reply) -> AnswerView {
    AnswerView {
        status: reply.verdict.status(),
        reason: reply.reason().map(str::to_string),
        rows: reply.rows(),
    }
}

fn canonical(view: &AnswerView) -> String {
    let mut out = format!("{}\n", view.status);
    if let Some(reason) = &view.reason {
        out.push_str(reason);
        out.push('\n');
    }
    for row in &view.rows {
        out.push_str(&format!(
            "{}|{}|{}|{}\n",
            row.page,
            row.quote,
            row.id.clone().unwrap_or_default(),
            row.proof.clone().unwrap_or_default()
        ));
    }
    out
}

/// Split a counterfactual prompt at the first comma, semicolon, or question
/// mark. The prefix must be a negative hypothesis; the suffix must ask.
fn split_counterfactual(prompt: &str) -> Option<(String, String)> {
    let lower = prompt.to_lowercase();
    let cue = [
        "what if ",
        "if ",
        "suppose ",
        "supposing ",
        "had ",
        "without ",
    ]
    .into_iter()
    .find(|cue| lower.starts_with(cue))?;
    let after = &prompt[cue.len()..];
    let boundary = after
        .char_indices()
        .find(|(_, ch)| matches!(ch, ',' | ';' | '?'))
        .map(|(at, _)| at)?;
    let assumption = after[..boundary].trim();
    let main = after[boundary + 1..].trim();
    if assumption.is_empty() || main.is_empty() {
        return None;
    }
    let assumption_lower = assumption.to_lowercase();
    let negated = assumption_lower.contains(" not ")
        || assumption_lower.contains("n't")
        || assumption_lower.contains(" never ");
    if cue != "without " && !negated {
        return None;
    }
    let main_lower = main.to_lowercase();
    let asks = main_lower.split_whitespace().any(|word| {
        matches!(
            word,
            "who"
                | "what"
                | "which"
                | "how"
                | "did"
                | "does"
                | "is"
                | "are"
                | "was"
                | "were"
                | "would"
                | "can"
                | "should"
        )
    });
    if !asks {
        return None;
    }
    Some((assumption.to_string(), main.to_string()))
}

/// The events the assumption negates: the mentioned entities must fill roles
/// and the verb must be an attested kind.
fn match_events<'a>(
    assumption: &str,
    main: &str,
    ledger: &'a Ledger<'a>,
    field: &FieldReport,
) -> Result<Vec<&'a EventRow>, String> {
    let index = ledger.index;
    let graph = ledger.graph;
    let wordnet = ledger.wordnet;
    let tokens = tokenize(&assumption.to_lowercase());
    let aliases = clause::aliases(index);
    let entities =
        clause::entity_spans(&tokens, &aliases).map_err(|unparsed| unparsed.to_string())?;
    if entities.is_empty() {
        return Err(format!("no entity in the assumption `{assumption}`"));
    }
    let short = clause::short_name_map(index);
    let known: BTreeSet<String> = graph.admitted().map(|event| event.kind.clone()).collect();
    let mut kinds: Vec<String> = Vec::new();
    for token in &tokens {
        if clause::is_question_word(token) || crate::reader::stopword(token) {
            continue;
        }
        // A surface form is not a lemma: `summarized` must find the attested
        // `summarize`, and `saw` must find `see`.
        for kind in &known {
            if *kind == *token
                || crate::cues::forms(kind).contains(token)
                || wordnet.inflected_lemma(token) == *kind
            {
                if !kinds.contains(kind) {
                    kinds.push(kind.clone());
                }
                break;
            }
        }
    }
    if kinds.is_empty()
        && let Some((_, kind)) =
            clause::kind_of_question(&tokenize(&main.to_lowercase()), graph, wordnet)
    {
        kinds.push(kind);
    }
    if kinds.is_empty() {
        return Err(format!("no attested event kind in `{assumption}`"));
    }
    // The same phrase rule as the yes/no path: `Dzogpa Chenpo meditation` is
    // one noun phrase; `meditation` is the head, not a second role.
    let regions: BTreeSet<usize> = graph
        .admitted()
        .filter(|event| kinds.contains(&event.kind))
        .map(|event| event.page)
        .collect();
    let drop: BTreeSet<usize> = entities
        .iter()
        .filter(|(id, position, length)| {
            *length == 1
                && entities.iter().any(|(other, start, width)| {
                    other != id && *width > 1 && start + width == *position
                })
                && !regions.iter().any(|page| {
                    field
                        .region(*page)
                        .is_some_and(|region| region.roster.iter().any(|entry| entry.id == *id))
                })
        })
        .map(|(_, position, _)| *position)
        .collect();
    let entities: Vec<(String, usize, usize)> = entities
        .into_iter()
        .filter(|(_, position, _)| !drop.contains(position))
        .collect();
    let mut matches: Vec<&EventRow> = Vec::new();
    for kind in &kinds {
        let found: Vec<&EventRow> = graph
            .admitted()
            .filter(|event| event.kind == *kind)
            .filter(|event| {
                entities.iter().all(|(id, _, _)| {
                    event
                        .roles
                        .values()
                        .any(|value| clause::role_matches(&short, index, value.as_str(), id))
                })
            })
            .collect();
        if !found.is_empty() {
            matches = found;
            break;
        }
    }
    Ok(matches)
}

/// `who would summarize it?` takes the patient of the retracted event. A
/// pronoun is only resolved from the assumption, never from the document.
fn resolve_pronoun(main: &str, matches: &[&EventRow], index: &IndexReport) -> String {
    let mut patients: BTreeSet<&str> = BTreeSet::new();
    for event in matches {
        if let Some(patient) = event.roles.get("patient") {
            patients.insert(patient.as_str());
        }
    }
    if patients.len() != 1 {
        return main.to_string();
    }
    let patient = *patients.iter().next().expect("one patient");
    let display = clause::display(index, patient);
    let words: Vec<&str> = main.split_whitespace().collect();
    let lower: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let Some(position) = lower.iter().position(|word| {
        let word = word.trim_matches(|ch: char| !ch.is_alphanumeric());
        word == "it" || word == "them"
    }) else {
        return main.to_string();
    };
    // Keep the question mark: `it?` -> `Dzogpa Chenpo?`.
    let punctuation: String = words[position]
        .chars()
        .rev()
        .take_while(|ch| !ch.is_alphanumeric())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let mut replaced: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    replaced[position] = format!("{display}{punctuation}");
    replaced.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counterfactual_forms_split() {
        for prompt in [
            "If Mipham had not summarized the meditation, who would summarize it?",
            "Suppose Mipham didn't summarize the meditation; who would summarize it?",
            "Had Mipham not summarized the meditation, who would summarize it?",
            "What if Mipham had not summarized the meditation? Who would summarize it?",
            "Without Mipham, who summarizes the meditation?",
        ] {
            assert!(split_counterfactual(prompt).is_some(), "{prompt}");
        }
    }

    #[test]
    fn a_plain_conditional_is_not_a_counterfactual() {
        assert!(split_counterfactual("If it rains, who goes outside?").is_none());
        assert!(split_counterfactual("Who saw Alia?").is_none());
    }
}
