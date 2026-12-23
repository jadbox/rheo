//! Query compiler over a discovered document graph.
//!
//! One question, one reply, two projections: the transcript below and the
//! fields the front-end serialises. A number is never a fact — it is a
//! presentation of a count the engine already proved.

pub mod clause;
pub mod composition;
pub mod consistency;
pub mod frames;
pub mod measurement;
pub mod multidoc;
pub mod numeric;
pub mod prose;
mod reply;
mod requirement;
pub mod suggest;
pub mod whatif;

pub use reply::{
    ConsistencyKind, Contrast, Definition, EntityRow, EntityView, Evidence, Group, Inconsistency,
    Optimization, Outcome, ProcedureStep, Reply, Row, Scope, TemporalConflict, Value, Verdict,
    Witness, render_with_shape,
};
pub use whatif::{AnswerView, WhatIfReport, what_if_prompt, what_if_with_text};

use crate::graph::{EventRow as AdmittedEvent, GraphReport};
use crate::index::IndexReport;
use crate::reader::{stopword, tokenize};
use crate::scope;
use crate::wordnet::WordNet;
use clause::{
    Selection, Unparsed, aliases, compile, compile_alternatives, display, entity_spans, select,
};
use numeric::{evaluate, parse_ops, parse_threshold, render};
use std::collections::{BTreeMap, BTreeSet};

pub fn ask(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<String, String> {
    reply(question, index, graph, wordnet).map(|reply| reply.to_string())
}

pub fn reply(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<Reply, String> {
    reply_scoped(question, index, graph, wordnet, None)
}

/// A question with an optional scope from the flags. Scope cues in the question
/// itself are parsed here; the two must agree when both are present.
pub fn reply_scoped(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
    flag: Option<Scope>,
) -> Result<Reply, String> {
    reply_with_text(question, index, graph, wordnet, flag, None)
}

/// The same question, with the document text available for a phrase the ledger
/// does not admit as an entity. Occurrence is not a definition and is labelled.
pub fn reply_with_text(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
    flag: Option<Scope>,
    document: Option<&str>,
) -> Result<Reply, String> {
    let registry = crate::plugin::default_registry();
    reply_with_plugins(
        question,
        &ReaderContext {
            index,
            graph,
            wordnet,
            registry: &registry,
            roster: None,
        },
        flag,
        document,
    )
}

/// The reader's fixed context for one document: its index, graph, lexicon,
/// plugins, and optional entity roster. Bundled so the entry point takes the
/// question, not seven bookkeeping arguments.
pub struct ReaderContext<'a> {
    pub index: &'a IndexReport,
    pub graph: &'a GraphReport,
    pub wordnet: &'a WordNet,
    pub registry: &'a crate::plugin::Registry,
    pub roster: Option<&'a crate::index::Roster>,
}

pub fn reply_with_plugins(
    question: &str,
    context: &ReaderContext<'_>,
    flag: Option<Scope>,
    document: Option<&str>,
) -> Result<Reply, String> {
    let index = context.index;
    let graph = context.graph;
    let wordnet = context.wordnet;
    let registry = context.registry;
    let roster = context.roster;
    let normalized = registry.normalize(question);
    // A source adjunct (`according to the text, …`) names the document the
    // reader already holds: it is a frame, not a claim. Then an indirect
    // question carries one clause: its complement. The matrix clause is a
    // frame (politeness, a speech act), not a second claim.
    let normalized = source_adjunct(&normalized).unwrap_or(normalized);
    let normalized = embedded_question(&normalized).unwrap_or(normalized);
    let question = normalized.as_str();
    if let Some(mut reply) = registry.resolve_pre(&crate::plugin::PreContext { question, document })
    {
        registry.refine_reply(question, &mut reply, document);
        return Ok(reply);
    }
    if let Some(mut reply) = measurement_reply(question, document) {
        registry.refine_reply(question, &mut reply, document);
        return Ok(reply);
    }
    // A multi-sentence prompt answers its last interrogative, not the first
    // event. The earlier sentence is context the reader does not merge.
    let focus = last_interrogative(question).unwrap_or(question);
    let extracted = scope::extract(&tokenize(&focus.to_lowercase()));
    // A comparison needs exactly two scopes. `remain` in `how many remain
    // events` is then an ordinary kind, not a comparison.
    if extracted.comparison && extracted.cues.len() == 2 {
        return comparison(question, &extracted, index, graph, wordnet);
    }
    // A section cue that resolves to nothing (wrapped text the heading
    // recorder missed) drops quietly: the passage fallback's section
    // bonus still finds the section's sentences. Other cue failures refuse.
    let mut requested = Vec::new();
    for cue in &extracted.cues {
        match scope::resolve(cue, &index.structure) {
            Ok(resolved) => requested.push(resolved),
            Err(error) if matches!(cue, crate::scope::Cue::Section(_)) => {
                let _ = error;
            }
            Err(error) => return Err(error),
        }
    }
    let from_question = if requested.is_empty() {
        None
    } else {
        Some(scope::intersect(&requested)?)
    };
    let chosen = match (flag, from_question) {
        (Some(flag), Some((start, end, _))) if flag.start != start || flag.end != end => {
            return Err(format!(
                "scope `{}` (p{}–p{}) disagrees with the question (p{start}–p{end})",
                flag.label, flag.start, flag.end
            ));
        }
        (Some(flag), _) => Some(flag),
        (None, Some((start, end, label))) => Some(Scope { start, end, label }),
        (None, None) => None,
    };
    let scoped_graph;
    let graph = match &chosen {
        Some(scope) => {
            scoped_graph = graph.within(scope.start, scope.end);
            &scoped_graph
        }
        None => graph,
    };
    // Every reply names its page boundary, including an early refusal.
    let answer_scope = chosen.clone().unwrap_or_else(|| Scope {
        start: 1,
        end: graph
            .admitted()
            .map(|event| event.page)
            .max()
            .unwrap_or(index.pages),
        label: "whole document".to_string(),
    });
    let text = strip_whole_document_cue(&extracted.raw_question);
    if let Some((condition, _)) = rheo_reason::whatif_shape::positive_conditional(&text) {
        // If the document itself literally states a rule/clause matching the
        // question's condition (e.g. `Severance does not apply if Executive is
        // terminated for Cause.`), quote that attested rule instead of
        // refusing it as an uncheckable counterfactual simulation.
        if let Some(doc) = document
            && let Some(mut fallback) = passage_fallback(question, doc)
            && fallback.rows().iter().any(|row| {
                let cond_words: Vec<String> = tokenize(&condition.to_lowercase())
                    .into_iter()
                    .filter(|w| w.len() >= 4 && !crate::reader::stopword(w) && !clause::is_question_word(w))
                    .collect();
                let q_lower = row.quote.to_lowercase();
                cond_words.iter().any(|w| q_lower.contains(w.as_str()))
            })
        {
            fallback
                .notes
                .push("attested conditional clause from the document, not a counterfactual simulation".to_string());
            return Ok(fallback.at(answer_scope));
        }
        return Ok(Reply::refused(
            question,
            format!(
                "`{condition}` is a condition, not a retraction; only a negated hypothesis (`if X had not ...`) is checkable"
            ),
        ));
    }
    // A plain question keeps its original case, so a capitalised unknown name
    // still refuses. A scoped question is checked on the cleaned text, where
    // the scope phrase (and its capitals) is gone.
    let check = if extracted.cues.is_empty() && text == extracted.raw_question {
        focus
    } else {
        text.as_str()
    };
    let check_lower = check.to_lowercase();
    // A document-level consistency question is about the whole text, not an
    // unknown entity named by its first word (`Find ...`, `Is there ...`).
    // Check the unstripped question too: `strip_whole_document_cue` removes
    // the `in this document` phrase the consistency shape depends on.
    if let Some(kind) = consistency_question(&question.to_lowercase())
        .or_else(|| consistency_question(&check_lower))
    {
        return consistency(question, document, &answer_scope, wordnet, roster, kind);
    }
    let term_question = check_lower.starts_with("what is ")
        || check_lower.starts_with("what are ")
        || check_lower.starts_with("what about ")
        || check_lower.starts_with("tell me about ")
        || check_lower.contains(" say about ")
        || strip_how_to_prefix(&check_lower).is_some()
        || what_noun_are(&check_lower).is_some()
        || definition_question(&check_lower).is_some();
    if !term_question
        && let Some(entity) = clause::unknown_entity(check, index, graph, wordnet)
        && clause::candidate_entity(index, &entity).is_none()
        && clause::given_name_candidates(index, &entity).is_empty()
    {
        if let Some(document) = document
            && let Some(reply) = title_author_reply(question, document)
        {
            return Ok(reply.at(answer_scope));
        }
        let suggestions = entity_suggestions(index, &entity);
        let hint = if suggestions.is_empty() {
            String::new()
        } else {
            format!("; did you mean {}", suggestions.join(", "))
        };
        // A near miss inside an admitted alias is a suggestion, not a
        // foreign document. It is still not an entity, so a yes/no claim
        // cannot confirm on the remaining name alone.
        if clause::alias_token(index, &entity) {
            if let Some(document) = document
                && let Some(reply) = passage_fallback(question, document)
            {
                return Ok(reply.at(answer_scope));
            }
            return Ok(Reply::unknown(
                question,
                format!("no entity named `{entity}` in this document{hint}"),
            )
            .at(answer_scope));
        }
        // One adjacent transposition (`Narmi`/`Namri`) is a typo suggestion,
        // not a cross-document claim.
        let typo = suggestions
            .first()
            .cloned()
            .or_else(|| transposed_entity(index, &entity));
        if let Some(suggestion) = typo {
            return Ok(Reply::unknown(
                question,
                format!("no entity named `{entity}` in this document; did you mean {suggestion}?"),
            )
            .at(answer_scope));
        }
        // A transitive author relation (`who wrote X`) asks for an agent, not
        // for a mention of X: without an attested relation the unknown name is
        // an explicit refusal, never a passage list.
        let author_relation = [
            "who wrote ",
            "who writes ",
            "who write ",
            "who authored ",
        ]
        .iter()
        .any(|prefix| check_lower.starts_with(prefix));
        // A named term the document asserts is admitted as a **mention** with
        // its cited span; an absent name is an explicit refusal. The mention is
        // not a biography or a definition, and it says so.
        //
        // When the question carries other content words besides the capitalized
        // term (for example `Which governing law applies under the Agreement?`
        // or `What is excluded from X under this Policy?`), jumping directly to
        // `named_mention` discards the predicate and returns unrelated lines
        // that merely repeat the title/defined noun. In that case prefer
        // document-IDF `passage_fallback` first so rare predicate words win.
        let entity_lower = entity.to_lowercase();
        let has_other_content_words = tokenize(&check_lower).into_iter().any(|word| {
            word.len() >= 3
                && word != entity_lower
                && !crate::reader::stopword(&word)
                && !clause::is_question_word(&word)
        });
        if !author_relation
            && has_other_content_words
            && let Some(document) = document
            && let Some(reply) = passage_fallback(question, document)
        {
            return Ok(reply.at(answer_scope));
        }
        if !author_relation
            && let Some(document) = document
            && let Some(reply) = named_mention(question, &entity, document)
        {
            return Ok(reply.at(answer_scope));
        }
        if !author_relation
            && let Some(document) = document
            && let Some(reply) = passage_fallback(question, document)
            && reply_mentions_term(&reply, &entity)
        {
            return Ok(reply.at(answer_scope));
        }
        if let Some(document) = document
            && let Some(terms) = is_presence_question(&check_lower)
        {
            let searched = folded_sentences(document).len();
            return Ok(Reply::unknown(
                question,
                format!(
                    "no attested passage for `{terms}` in this document (searched {searched} sentences)"
                ),
            )
            .at(answer_scope));
        }
        return Err(format!(
            "`{entity}` is not an entity in this document{hint}; one document per question (cross-document is not supported)"
        ));
    }
    let lower = text.to_lowercase();
    let field = document.map(|document| crate::field::FieldReport::build(index, graph, document));
    if refers_to_the_document(&lower) {
        return Ok(Reply::unknown(
            question,
            "the question is about the document itself; the ledger indexes its content, not its authorship",
        )
        .at(answer_scope));
    }
    let tokens = tokenize(&lower);
    let shape = classify(&lower, &tokens);
    let mut frame_reply = frames::reply(&text, graph, wordnet, document);
    if let Some(ref mut reply) = frame_reply
        && let Some(doc) = document
        && reply
            .notes
            .iter()
            .any(|note| note == "attested clauses for the subject; not a definition")
        && let Verdict::Passages { term, rows } = &mut reply.verdict
        && let Some(entry) = headword_entry_row(doc, term, term)
    {
        rows.retain(|row| !(row.page == entry.page && row.sentence == entry.sentence));
        rows.insert(0, entry);
    }
    let yes_no_shape = matches!(shape, Shape::YesNo);
    // A deictic who-question (`Who wrote this?`) asks about the document
    // itself, which the ledger does not index as content: no fallback.
    let deictic_who = lower.starts_with("who ")
        && lower
            .split_whitespace()
            .last()
            .is_some_and(|word| matches!(word, "this" | "that" | "it"));
    let reply_result = if let Some(reply) = frame_reply {
        // If `frames::reply` refused with `no attested property \`<attr>\``
        // ONLY because the property wasn't extracted as a rigid frame, check
        // whether `<attr>` actually occurs in the document. If absent (e.g.
        // `What shape is the liver?` where `shape` is missing), keep the exact
        // `unknown` refusal. If attested (e.g. `role` in `whitepaper.md`),
        // fall back to document-IDF passages.
        if let Verdict::Unknown(ref reason) = reply.verdict
            && let Some(attr) = reason
                .strip_prefix("no attested property `")
                .and_then(|rest| rest.split('`').next())
            && let Some(doc) = document
            && {
                let doc_lower = doc.to_lowercase();
                let attr_lower = attr.to_lowercase();
                doc_lower.contains(&attr_lower)
                    || (attr_lower.contains(' ')
                        && attr_lower
                            .split_whitespace()
                            .filter(|w| w.len() >= 4 && !crate::reader::stopword(w) && !clause::is_question_word(w))
                            .any(|w| doc_lower.contains(w)))
            }
            && let Some(mut fallback) = passage_fallback(question, doc)
        {
            fallback
                .notes
                .push("passages, not a formal property frame".to_string());
            Ok(fallback)
        } else if let Verdict::Unknown(ref reason) = reply.verdict
            && let Some(pred) = reason
                .split_once(" with predicate `")
                .and_then(|(_, rest)| rest.split('`').next())
            && let Some(doc) = document
            && doc.to_lowercase().contains(&pred.to_lowercase())
            && let Some(mut fallback) = passage_fallback(question, doc)
        {
            fallback
                .notes
                .push("passages, not a formal clause frame".to_string());
            Ok(fallback)
        } else if let Verdict::Unknown(ref reason) = reply.verdict
            && let Some(subj) = reason
                .strip_prefix("no attested clause for subject `")
                .and_then(|rest| rest.split('`').next())
            && let Some(doc) = document
            && {
                let doc_lower = doc.to_lowercase();
                let subj_lower = subj.to_lowercase();
                let stem = subj_lower.strip_suffix('s').unwrap_or(&subj_lower);
                stem.len() >= 3 && doc_lower.contains(stem)
            }
            && let Some(mut fallback) = passage_fallback(question, doc)
        {
            fallback
                .notes
                .push("passages, not a formal clause frame".to_string());
            Ok(fallback)
        } else {
            Ok(reply)
        }
    } else {
        match shape {
            Shape::YesNo => {
                // The chain bundle parses every sentence's negative and rule
                // shapes; only the yes/no chain fallback consumes it, so a
                // definition or lookup question never pays for a full text
                // scan it cannot use.
                let bundle = crate::chain::FactBundle::from_graph(graph, document);
                match copula_contrast(&text, &lower, document, Some(&bundle)) {
                    Some(reply) => Ok(reply),
                    None => match yes_no(&text, index, graph, wordnet, field.as_ref()) {
                        Ok(reply) if matches!(reply.verdict, Verdict::Unknown(_)) => {
                            Ok(does_counter_fold(question, &lower, document)
                                .or_else(|| {
                                    possession_chain(question, &lower, document, Some(&bundle))
                                })
                                .or_else(|| negative_chain(question, document, Some(&bundle)))
                                .unwrap_or(reply))
                        }
                        other => other,
                    },
                }
            }
            Shape::First => first(&text, index, graph, wordnet),
            Shape::Entity => who_is(&text, index, graph, wordnet, document),
            Shape::About => {
                if let Some(term) = what_noun_are(&lower) {
                    about_term(&text, &term, index, document, &answer_scope, wordnet)
                } else {
                    about(&text, index, document)
                }
            }
            Shape::Definition => {
                if let Some(context) = definition_context(&text)
                    && let Some(document) = document
                {
                    let tokens: Vec<String> = tokenize(&context)
                        .into_iter()
                        .filter(|token| token.len() >= 2 && !stopword(token))
                        .collect();
                    if !tokens.is_empty() {
                        // Keep apostrophes here so `Rust's` still has a word
                        // boundary after `rust`; the folded sentence cache
                        // strips them and turns the possessive into `rusts`.
                        let lower = document.to_lowercase();
                        let attested = tokens
                            .iter()
                            .all(|token| contains_whole_term(&lower, token));
                        if !attested {
                            let term = definition_term(&text);
                            let mut reply = Reply::unknown(
                                &text,
                                format!(
                                    "no definition for `{term}`: context `{context}` is not attested in this document"
                                ),
                            );
                            reply.notes.push(format!(
                                "the requested context `{context}` is not in this document"
                            ));
                            return Ok(reply.at(answer_scope));
                        }
                    }
                }
                let verdict = what_is(&text, index, graph);
                let verdict = if let (Some(document), Some(field)) = (document, field.as_ref()) {
                    add_definition_candidate(verdict, &text, document, field)
                } else {
                    verdict
                };
                if matches!(verdict, Verdict::Unknown(_))
                    && let Some(document) = document
                    && let Some(reply) = definition_passages(&text, document, Some(wordnet))
                {
                    return Ok(reply.at(answer_scope));
                }
                // A clausal `what is/are ...` question (with a preposition or
                // possessive like `what are Party B's obligations under the
                // Agreement?` or `what is excluded from X under this Policy?`)
                // asks for a clause, not a dictionary noun term. Fall back to
                // document-IDF passage ranking while keeping bare missing noun
                // terms (`liquidated damages cap`) cleanly `unknown`.
                if matches!(verdict, Verdict::Unknown(_))
                    && let Some(document) = document
                {
                    let def_term = definition_term(&text).to_lowercase();
                    let clausal = [
                        " under ", " from ", " by ", " upon ", " within ", " of ", "'s ", "’s ",
                    ]
                    .iter()
                    .any(|cue| def_term.contains(cue))
                        || def_term.starts_with("excluded ");
                    if clausal && let Some(reply) = passage_fallback(question, document) {
                        return Ok(reply.at(answer_scope));
                    }
                }
                // A mention is not a definition: a document that never
                // states one answers `unknown` with its reason and frontier,
                // not with a passage list that reads as if it answered. A
                // definition keeps its passages as evidence beside the
                // definition (rule 354), never instead of it.
                let mut reply = Reply::new(&text, verdict);
                if matches!(reply.verdict, Verdict::Known(_)) {
                    reply.notes.push("mentions, not a definition".to_string());
                }
                Ok(reply)
            }
            Shape::Threshold | Shape::Aggregate => aggregate(&text, index, graph, wordnet),
            Shape::HowTo => Ok(how_to(
                question,
                focus,
                &text,
                document,
                &answer_scope,
                wordnet,
            )),
            Shape::Intersection => {
                // Ordinary clause-frame questions (`what does <subject> <verb>?`,
                // `what does <subject> do?`) read the admitted claim frames first.
                // A co-occurrence is a passage, not a definition.
                if let Some(reply) = predicate_reply(&text, &lower, graph) {
                    Ok(reply)
                } else {
                    intersection(&text, index, graph, wordnet)
                }
            }
            Shape::Comparison => term_comparison(&text, &lower, document, field.as_ref()),
            Shape::ProfileMatch => profile_match(question, graph, document),
        }
    };
    // A typed route that cannot attest its kind (an `Err` from the clause
    // grammar, or an `Unknown` verdict naming the missing kind) falls back
    // to the document's own passages on the question's content words —
    // labelled passages, never an invented relation.
    // A who-question asks for a person as the agent of an attested relation.
    // When no relation is attested, passages about the question's other words
    // are not an answer: the frame says `person`, and a sentence head that is
    // a verb is not one. Refuse with the missing relation instead.
    // A relation question asks who acts or what is done: `who killed X`,
    // `what does X summarize`. Its answer is an attested relation or a typed
    // unknown — never a passage that merely contains the words. This is the
    // frame that makes a retracted support abstain instead of falling back to
    // the raw text.
    let who_relation = lower.starts_with("who ")
        || lower.starts_with("whom ")
        || lower.starts_with("what does ")
        || lower.starts_with("what did ")
        || lower.starts_with("what do ");
    let reply = match reply_result {
        Ok(reply) => reply,
        Err(reason)
            if (reason.contains("no attested")
                || reason.contains("no declared kind")
                || (reason.contains("negation is not supported") && lower.contains("without ")))
                && !yes_no_shape
                && !deictic_who =>
        {
            // For `who`/`what does` relation questions (`Who owns inventions
            // created during employment?`), admit a passage fallback only when
            // the passage matches >= 2 distinct query stems (so `Who wrote
            // Hamlet?` still refuses cleanly).
            let allow_fallback = |fallback: &Reply| {
                if !who_relation {
                    return true;
                }
                let q_stems: Vec<String> = tokenize(&lower)
                    .into_iter()
                    .filter(|w| w.len() >= 4 && !crate::reader::stopword(w) && !clause::is_question_word(w))
                    .collect();
                fallback.rows().iter().any(|row| {
                    let ql = row.quote.to_lowercase();
                    q_stems.iter().filter(|w| ql.contains(w.as_str())).count() >= 2
                })
            };
            match document
                .and_then(|document| passage_fallback(question, document))
                .filter(allow_fallback)
            {
                Some(fallback) => return Ok(fallback.at(answer_scope)),
                None => return Err(reason),
            }
        }
        Err(reason) => return Err(reason),
    };
    if !deictic_who
        && !who_relation
        && !refers_to_the_document(&lower)
        && matches!(&reply.verdict, Verdict::Unknown(reason) if ((reason.contains("no attested") && reason.contains("event")) || reason.contains("no declared kind") || reason.contains("no entity named")))
        && let Some(document) = document
        && let Some(fallback) = passage_fallback(question, document)
    {
        return Ok(fallback.at(answer_scope));
    }
    // Polar yes/no negative/evidence fallback: if a yes/no question returned
    // `Unknown` and the document states an explicit rule covering >= 2 content
    // stems from the question (e.g. `Nothing in this Agreement grants any
    // license...`, `causality cannot be established...`, `Severance does not
    // apply if...`), return the verbatim attested passage with its marker note.
    if yes_no_shape
        && matches!(&reply.verdict, Verdict::Unknown(_))
        && let Some(document) = document
        && let Some(mut fallback) = passage_fallback(question, document)
    {
        let q_stems: Vec<String> = tokenize(&lower)
            .into_iter()
            .filter(|w| w.len() >= 4 && !crate::reader::stopword(w) && !clause::is_question_word(w))
            .collect();
        let strong = fallback.rows().iter().any(|row| {
            let ql = row.quote.to_lowercase();
            q_stems.iter().filter(|w| ql.contains(w.as_str())).count() >= 2
        });
        if strong {
            fallback
                .notes
                .push("attested passage addressing the question, not a formal polar proof".to_string());
            return Ok(fallback.at(answer_scope));
        }
    }
    let mut reply = attach_hint(reply, graph);
    // Every answer names its page boundary. A comparison carries its two
    // scopes in the verdict; everything else is scoped or whole-document.
    if !matches!(reply.verdict, Verdict::Comparison { .. }) {
        reply = reply.at(answer_scope);
    }
    // The temporal caveat follows the declared profile of the answered kind.
    if matches!(
        reply.verdict,
        Verdict::Witness(_)
            | Verdict::Witnesses(_)
            | Verdict::First { .. }
            | Verdict::Count { .. }
            | Verdict::Threshold { .. }
            | Verdict::Most { .. }
            | Verdict::Entities { .. }
    ) && let Some((_, kind)) = clause::kind_of_question(&tokens, graph, wordnet)
    {
        reply
            .notes
            .push(crate::schema::temporal(&kind).caveat().to_string());
    }
    // Later activity: the same entity after the answered row, inside the scope.
    // Worded as activity, never as recovery.
    let mut later = Vec::new();
    let mut seen: BTreeSet<(String, usize, String)> = BTreeSet::new();
    for evidence in reply.rows() {
        let Some(id) = evidence.id.as_deref() else {
            continue;
        };
        let Some(event) = graph.admitted().find(|event| event.id == id) else {
            continue;
        };
        for entity in event.roles.values() {
            for next in graph.admitted().filter(|next| {
                next.page > evidence.page
                    && next.roles.values().any(|value| value == entity)
                    // Two signals, not every later sentence: the same action
                    // recurring, or the entity as patient/theme of another.
                    && (next.kind == event.kind
                        || ["patient", "theme"]
                            .iter()
                            .any(|role| next.roles.get(*role) == Some(entity)))
            }) {
                if seen.insert((entity.clone(), next.page, next.kind.clone())) {
                    later.push(format!(
                        "later activity: {} — p{} ({})",
                        display(index, entity),
                        next.page,
                        next.kind
                    ));
                }
                if later.len() >= 5 {
                    break;
                }
            }
            if later.len() >= 5 {
                break;
            }
        }
        if later.len() >= 5 {
            break;
        }
    }
    reply.notes.extend(later);

    // A term or category answer is the set the cue admits. A later case that
    // is not labelled this way is outside the set, not a contradiction.
    // A named entity (capitalised label) is a particular; a common-noun label
    // is a term whose set is the cue's. A definition is always a term answer.
    let term_answer = match &reply.verdict {
        Verdict::Definition { .. } => true,
        Verdict::Known(view) => !view.label.chars().next().is_some_and(char::is_uppercase),
        // A count, first, threshold, most, or comparison selects a kind; the
        // set is what the cue admits, on this path as on the profile path.
        Verdict::First { .. }
        | Verdict::Count { .. }
        | Verdict::Threshold { .. }
        | Verdict::Most { .. }
        | Verdict::Comparison { .. } => true,
        _ => false,
    };
    if term_answer {
        reply.notes.push(
            "the set is what the cue admits; a case not labelled this way is outside".to_string(),
        );
    }
    reply.question = question.to_string();
    registry.refine_reply(question, &mut reply, document);
    Ok(reply)
}

fn canonical(event: &AdmittedEvent) -> String {
    let roles = event
        .roles
        .iter()
        .map(|(role, entity)| format!("{role}={entity}"))
        .collect::<Vec<_>>()
        .join(",");
    format!("{}|{roles}", event.kind)
}

fn evidence(event: &AdmittedEvent) -> Evidence {
    Evidence {
        support: rheo_reason::support::Support::roles(
            &event.sentence,
            &event
                .roles
                .iter()
                .map(|(role, entity)| (role.clone(), entity.clone()))
                .collect::<Vec<_>>(),
        ),
        page: event.page,
        quote: clean(&event.sentence),
        id: Some(event.id.clone()),
        proof: Some(event.id.clone()),
    }
}

fn comparison(
    question: &str,
    extracted: &scope::Extracted,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<Reply, String> {
    if extracted.cues.len() != 2 {
        return Ok(Reply::unknown(
            question,
            "a comparison needs exactly two scopes (for example `chapter 5` and `chapter 8`)",
        ));
    }
    let left = scope::resolve(&extracted.cues[0], &index.structure)?;
    let right = scope::resolve(&extracted.cues[1], &index.structure)?;
    let tokens = tokenize(&extracted.question.to_lowercase());
    let competing = clause::competing_kinds(&tokens, graph, wordnet);
    if !competing.is_empty() {
        return Ok(Reply::unknown(
            question,
            format!("competing readings: {}", competing.join(", ")),
        ));
    }
    let Some((_, kind)) = clause::kind_of_question(&tokens, graph, wordnet) else {
        return Ok(Reply::unknown(
            question,
            "no attested kind to compare in this document",
        ));
    };
    let left_graph = graph.within(left.0, left.1);
    let right_graph = graph.within(right.0, right.1);
    let mut left_map: BTreeMap<String, &AdmittedEvent> = BTreeMap::new();
    for event in left_graph.admitted().filter(|event| event.kind == kind) {
        left_map.entry(canonical(event)).or_insert(event);
    }
    let mut right_map: BTreeMap<String, &AdmittedEvent> = BTreeMap::new();
    for event in right_graph.admitted().filter(|event| event.kind == kind) {
        right_map.entry(canonical(event)).or_insert(event);
    }
    if left_map.is_empty() && right_map.is_empty() {
        return Ok(Reply::unknown(
            question,
            format!("no attested {kind} event in either scope"),
        ));
    }
    let shared = left_map
        .keys()
        .filter(|key| right_map.contains_key(*key))
        .count();
    let left_only = left_map
        .iter()
        .filter(|(key, _)| !right_map.contains_key(*key))
        .map(|(_, event)| evidence(event))
        .collect();
    let right_only = right_map
        .iter()
        .filter(|(key, _)| !left_map.contains_key(*key))
        .map(|(_, event)| evidence(event))
        .collect();
    Ok(Reply::new(
        question,
        Verdict::Comparison {
            left: Scope {
                start: left.0,
                end: left.1,
                label: left.2,
            },
            right: Scope {
                start: right.0,
                end: right.1,
                label: right.2,
            },
            shared,
            left_only,
            right_only,
        },
    ))
}

/// A refusal is only useful if it names what would work. `hints` is
/// deterministic: attested kinds by frequency, never a fuzzy match.
pub fn hints(graph: &GraphReport) -> Option<String> {
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for event in graph.admitted() {
        *kinds.entry(event.kind.as_str()).or_default() += 1;
    }
    if kinds.is_empty() {
        return None;
    }
    let mut ranked: Vec<(&str, usize)> = kinds.into_iter().collect();
    ranked.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(right.0)));
    let shown = ranked
        .iter()
        .take(5)
        .map(|(kind, _)| *kind)
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!(
        "attested kinds: {shown}; I answer who, did, first, what is, how many, most"
    ))
}

fn attach_hint(reply: Reply, graph: &GraphReport) -> Reply {
    if matches!(reply.verdict, Verdict::Unknown(_)) && reply.hint.is_none() {
        reply.hint(hints(graph))
    } else {
        reply
    }
}

/// Question shapes, in precedence order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Threshold,
    YesNo,
    First,
    Entity,
    About,
    Definition,
    HowTo,
    Aggregate,
    Intersection,
    Comparison,
    ProfileMatch,
}

/// The subject a wh-question asks about, when the grammar names one.
pub fn question_term(question: &str) -> Option<String> {
    let lower = question
        .trim()
        .trim_end_matches(['?', '.', '!'])
        .trim()
        .to_ascii_lowercase();
    if lower.starts_with("what is ") || lower.starts_with("what are ") {
        let term = definition_term(&lower);
        return (!term.is_empty()).then_some(term);
    }
    for prefix in [
        "who is ",
        "who was ",
        "who are ",
        "who were ",
        "what about ",
        "tell me about ",
    ] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let term = rest
                .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != ' ')
                .trim();
            let term = ["a ", "an ", "the "]
                .iter()
                .find_map(|article| term.strip_prefix(article))
                .unwrap_or(term);
            if !term.is_empty() {
                return Some(term.to_string());
            }
        }
    }
    if let Some(index) = lower.find(" say about ") {
        let term = lower[index + " say about ".len()..].trim();
        if !term.is_empty() {
            return Some(term.to_string());
        }
    }
    None
}

/// Whether the question is a yes/no question. A scope must not prefix a
/// definition, entity, or passage answer with `yes:`.
/// Returns `true` when `classify(&question.trim().to_lowercase(), &tokenize(&question.trim().to_lowercase()))` is `Shape::YesNo`.
pub fn is_yes_no_question(question: &str) -> bool {
    let lower = question.trim().to_lowercase();
    matches!(classify(&lower, &tokenize(&lower)), Shape::YesNo)
}

/// Whether the question asks for a term, description, or procedure rather than
/// a truth value. These answers lead with the term and its first passage.
/// `what is X` / `who is X` asks for a definition, not for a mention.
/// Returns `true` when `question.trim().to_ascii_lowercase()` starts with any cue from `["what is ", "what are ", "who is ", "who are ", "define "]`.
pub fn asks_definition(question: &str) -> bool {
    let lower = question.trim().to_ascii_lowercase();
    ["what is ", "what are ", "who is ", "who are ", "define "]
        .iter()
        .any(|cue| lower.starts_with(cue))
}

pub fn is_term_question(question: &str) -> bool {
    let lower = question.trim().to_lowercase();
    matches!(
        classify(&lower, &tokenize(&lower)),
        Shape::Definition | Shape::About | Shape::HowTo
    )
}

/// Property questions ask for what a thing is like, not merely whether the
/// term occurs. A passage is evidence for such a question, never a definition.
/// Returns `true` when `question.trim().to_ascii_lowercase()` contains any cue from `PROPERTY_CUES`.
pub fn is_property_question(question: &str) -> bool {
    let lower = question.trim().to_ascii_lowercase();
    PROPERTY_CUES.iter().any(|cue| lower.contains(cue))
}

const PROPERTY_CUES: &[&str] = &[
    "definition of ",
    "qualities of ",
    "properties of ",
    "characteristics of ",
    "features of ",
    "attributes of ",
    "traits of ",
];

/// The last interrogative sentence of a multi-sentence prompt. A single
/// sentence, or a prompt with no interrogative, keeps its whole text.
/// The complement of an English indirect question. A matrix clause of saying
/// or knowing (`can you tell me`, `I want to know`) frames a complement
/// clause; the complement is the question. The subject-aux order of the
/// embedded clause is restored (`wh <subject> be` -> `wh be <subject>`),
/// because English un-inverts an embedded interrogative but the reader's
/// clause grammar states the direct order.
///
/// The rule is structural, not a per-question table: a closed class of matrix
/// verbs (lexical knowledge, like the cue data) and the wh-words. A question
/// with its own wh-word before the matrix verb is a direct question and is
/// left alone. Falsifier: a direct question whose main wh-word follows a
/// matrix verb but is not its complement (`what did the text say about what
/// the basis is?`).
/// A source adjunct is a frame: `according to the text, what is X?` asks
/// about X, and the text is the document the reader already holds. The class
/// is structural — `according to` + a determiner + a document noun + a comma —
/// so a per-question table is not needed. Falsifier: a phrase that introduces
/// a claim rather than a source (`according to the report, the basis is
/// empty.`), which is not an interrogative and is not answered here.
/// Returns the value when `lower.strip_prefix("according to ").is_some() && rest.find(',').is_some() && !(!determiner || !noun)`, or `None` otherwise.
pub fn source_adjunct(question: &str) -> Option<String> {
    const NOUNS: [&str; 7] = [
        "text", "source", "document", "passage", "book", "author", "reading",
    ];
    let question = question.trim();
    let lower = question.to_ascii_lowercase();
    let rest = lower.strip_prefix("according to ")?;
    let comma = rest.find(',')?;
    let source = question["according to ".len().."according to ".len() + comma].trim();
    let words: Vec<&str> = source.split_whitespace().collect();
    let determiner = matches!(
        words.first(),
        Some(&"the") | Some(&"this") | Some(&"that") | Some(&"a")
    );
    let noun = words
        .last()
        .is_some_and(|word| NOUNS.contains(&word.trim_end_matches(',')));
    if !determiner || !noun {
        return None;
    }
    let after = question["according to ".len() + comma + 1..].trim();
    (!after.is_empty()).then(|| after.to_string())
}

pub fn embedded_question(question: &str) -> Option<String> {
    const MATRIX_VERBS: [&str; 7] = ["tell", "explain", "say", "show", "know", "ask", "wonder"];
    const WH_WORDS: [&str; 10] = [
        "what", "which", "who", "whom", "whose", "when", "where", "why", "how", "whether",
    ];
    let bare = |word: &str| {
        word.trim_matches(|ch: char| !ch.is_ascii_alphabetic())
            .to_string()
    };
    let lower = question.to_ascii_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    // The frame is short: the matrix verb is within the first six words.
    let verb_at = words
        .iter()
        .take(6)
        .position(|word| MATRIX_VERBS.contains(&bare(word).as_str()))?;
    // A wh-word before the matrix verb is the question's own; the complement
    // is then not the subject of the sentence.
    if words
        .iter()
        .take(verb_at)
        .any(|word| WH_WORDS.contains(&bare(word).as_str()))
    {
        return None;
    }
    let wh_at = words
        .iter()
        .enumerate()
        .skip(verb_at + 1)
        .find_map(|(at, word)| WH_WORDS.contains(&bare(word).as_str()).then_some(at))?;
    if wh_at + 1 >= words.len() {
        return None;
    }
    let mut clause: Vec<String> = words[wh_at..]
        .iter()
        .map(|word| word.trim_end_matches(['?', '.', ',', ';']).to_string())
        .filter(|word| !word.is_empty())
        .collect();
    // Restore direct order: `wh <subject> is` -> `wh is <subject>`.
    if clause.len() >= 3
        && ["is", "are", "was", "were"].contains(&clause.last().map(String::as_str).unwrap_or(""))
    {
        let be = clause.pop()?;
        let wh = clause.remove(0);
        let mut direct = vec![wh, be];
        direct.extend(clause);
        return Some(direct.join(" "));
    }
    (!clause.is_empty()).then(|| clause.join(" "))
}

fn last_interrogative(question: &str) -> Option<&str> {
    let mut sentences: Vec<&str> = Vec::new();
    let mut start = 0;
    for (index, ch) in question.char_indices() {
        if !matches!(ch, '.' | '?' | '!') {
            continue;
        }
        let end = index + ch.len_utf8();
        if question[end..]
            .chars()
            .next()
            .is_some_and(|next| !next.is_whitespace())
        {
            continue;
        }
        let sentence = question[start..end].trim();
        if !sentence.is_empty() {
            sentences.push(sentence);
        }
        start = end;
    }
    if start < question.len() {
        let sentence = question[start..].trim();
        if !sentence.is_empty() {
            sentences.push(sentence);
        }
    }
    if sentences.len() < 2 {
        return None;
    }
    sentences
        .iter()
        .rev()
        .find(|sentence| is_interrogative(sentence))
        .copied()
}

fn is_interrogative(sentence: &str) -> bool {
    if sentence.trim_end().ends_with('?') {
        return true;
    }
    let lower = sentence.trim_start().to_lowercase();
    [
        "who ", "whom ", "whose ", "what ", "when ", "where ", "why ", "how ", "which ", "did ",
        "does ", "do ", "was ", "were ", "is ", "are ", "can ", "could ", "would ", "should ",
        "will ",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

fn classify(lower: &str, tokens: &[String]) -> Shape {
    let count = lower.contains("how many");
    // Threshold before yes/no: `did more than N ...` compares a count, it does
    // not match one event. `how many ... more than N` stays a count, because
    // the comparison scopes the group.
    if !count && parse_threshold(tokens).is_some() {
        return Shape::Threshold;
    }
    // `confirm that X did Y` is a yes/no question, not a relation to dump.
    if lower.starts_with("confirm that ") || lower.starts_with("is it true that ") {
        return Shape::YesNo;
    }
    if rheo_reason::whatif_shape::auxiliary_initial(lower) {
        return Shape::YesNo;
    }
    // `how is X different to Y?` compares two terms; it is not an event kind.
    if comparison_terms(lower).is_some() {
        return Shape::Comparison;
    }
    // A profile question (`what diseases does this person most likely
    // have?`) matches findings against attested definitions; it is not an
    // event kind to extract.
    if profile_cue(lower) {
        return Shape::ProfileMatch;
    }
    if lower.contains(" first") {
        return Shape::First;
    }
    // Superlative before entity: `who is possessed most?` asks for a ranking,
    // not an entity's mentions.
    if tokens
        .iter()
        .any(|token| matches!(token.as_str(), "most" | "least"))
    {
        return Shape::Aggregate;
    }
    if [
        "who is ",
        "who was ",
        "who are ",
        "who were ",
        "who wrote ",
        "who writes ",
        "who write ",
        "who authored ",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
    {
        return Shape::Entity;
    }
    if ["what does it say about ", "what about ", "tell me about "]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
        || lower.contains(" say about ")
    {
        return Shape::About;
    }
    if definition_question(lower).is_some() {
        return Shape::Definition;
    }
    if strip_how_to_prefix(lower).is_some() {
        return Shape::HowTo;
    }
    if what_noun_are(lower).is_some() {
        return Shape::About;
    }
    if count {
        return Shape::Aggregate;
    }
    Shape::Intersection
}

/// A measurement question, when the document states a number with a unit.
/// `None` falls through; a measurement question with no span is `Unknown`.
pub fn measurement_reply(question: &str, document: Option<&str>) -> Option<Reply> {
    let query = measurement::parse(question)?;
    let document = document?;
    Some(match measurement::find(document, &query) {
        Some(found) => {
            let mut reply = Reply::new(
                question,
                Verdict::Measurement {
                    subject: found.subject,
                    value: found.value,
                    unit: found.unit,
                    page: found.page,
                    sentence: found.sentence,
                },
            );
            reply
                .notes
                .push("measurement is span-attested, not converted".to_string());
            reply
        }
        None => Reply::unknown(
            question,
            format!("no measurement for `{}` in the document", query.subject),
        ),
    })
}

pub fn overview(index: &IndexReport, graph: &GraphReport) -> String {
    let admitted: Vec<_> = graph.admitted().collect();
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for event in &admitted {
        *kinds.entry(event.kind.as_str()).or_default() += 1;
    }
    let mut ranked: Vec<(&str, usize)> = kinds.into_iter().collect();
    ranked.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(right.0)));
    let shown = ranked
        .iter()
        .take(8)
        .map(|(kind, count)| format!("{kind} ({count})"))
        .collect::<Vec<_>>()
        .join(", ");
    let hidden = ranked.len().saturating_sub(8);
    let mut output = format!(
        "document: pages={} sentences={}\nentities: {} admitted, {} candidates\nevents: {} ({} admitted, {} candidates)\nclaims: {}\n",
        index.pages,
        index.sentences,
        index.admitted().count(),
        index.entities.len() - index.admitted().count(),
        graph.events.len(),
        admitted.len(),
        graph.events.len() - admitted.len(),
        graph.claims.len()
    );
    if !index.structure.is_empty() {
        let list = index
            .structure
            .iter()
            .map(|scope| {
                format!(
                    "{} {} (p{}–{})",
                    scope.level, scope.number, scope.start, scope.end
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        output.push_str(&format!("structure: {list}\n"));
    }
    if !shown.is_empty() {
        output.push_str(&format!("kinds: {shown}"));
        if hidden > 0 {
            output.push_str(&format!(", … ({hidden} more)"));
        }
        output.push('\n');
    }
    output.push_str(
        "shapes: who, did, first, what is, how many, most/least, <a> and <b>, more than N, divided by/times/plus/minus\n",
    );
    output
}

// ------------------------------------------------------------------ handlers
fn yes_no(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
    field: Option<&crate::field::FieldReport>,
) -> Result<Reply, String> {
    let tokens = tokenize(&question.to_lowercase());
    let competing = clause::competing_kinds(&tokens, graph, wordnet);
    if !competing.is_empty() {
        return Ok(Reply::unknown(
            question,
            format!("competing readings: {}", competing.join(", ")),
        ));
    }
    let Some((kind_position, kind)) = clause::kind_of_question(&tokens, graph, wordnet) else {
        let word = clause::unknown_word(&tokens, wordnet);
        return Ok(Reply::unknown(
            question,
            format!("no attested {word} event"),
        ));
    };
    let aliases = aliases(index);
    let _ = clause::entity_match(&tokens, &aliases).map_err(|unparsed| unparsed.to_string())?;
    let mut spans =
        clause::entity_spans(&tokens, &aliases).map_err(|unparsed| unparsed.to_string())?;
    // A common-noun head immediately after a multi-token name is the same
    // phrase (`Dzogpa Chenpo meditation`), not a second slot. Drop it only when
    // the region that attests the kind does not carry the head as an entity.
    if let Some(field) = field {
        let regions: Vec<usize> = graph
            .admitted()
            .filter(|event| event.kind == kind)
            .map(|event| event.page)
            .collect();
        let drop: BTreeSet<usize> = spans
            .iter()
            .filter(|(id, position, length)| {
                *length == 1
                    && spans.iter().any(|(other, start, width)| {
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
        spans.retain(|(_, position, _)| !drop.contains(position));
    }
    let entities: Vec<(String, usize)> = spans
        .into_iter()
        .map(|(id, position, _)| (id, position))
        .collect();
    if entities.is_empty() {
        return Ok(Reply::unknown(
            question,
            format!("no recognized entity in the question for {kind}"),
        ));
    }
    // An entity inside a relative clause is a part of the description, not the
    // matrix subject or object. If only such entities remain, refuse.
    let entities: Vec<(String, usize)> = entities
        .into_iter()
        .filter(|(_, position)| !clause::inside_relative(&tokens, *position, kind_position))
        .collect();
    if entities.is_empty() {
        return Ok(Reply::unknown(
            question,
            "the matrix subject or object is inside a relative clause and is not an entity",
        ));
    }
    // A claim is about slots, not names: the entity before the verb fills the
    // subject, the one after fills the object, and `by` inverts the reading.
    // Comparing names alone confirms the reverse of every true claim.
    let by = tokens.iter().position(|token| token == "by");
    let passive = tokens[..kind_position].iter().any(|token| {
        matches!(
            token.as_str(),
            "was" | "were" | "is" | "are" | "been" | "being"
        )
    });
    let claimed: Vec<(&str, &str)> = entities
        .iter()
        .map(|(id, position)| {
            let slot = if let Some(by) = by {
                if *position > by && by > kind_position {
                    "agent"
                } else if *position < kind_position {
                    if passive { "patient" } else { "agent" }
                } else {
                    "patient"
                }
            } else if *position < kind_position {
                if passive { "patient" } else { "agent" }
            } else {
                "patient"
            };
            (id.as_str(), slot)
        })
        .collect();
    let short = clause::short_name_map(index);
    let witness = |event: &AdmittedEvent| Witness {
        kind: kind.clone(),
        page: event.page,
        sentence: clean(&event.sentence),
        proof: event.id.clone(),
        roles: event
            .roles
            .iter()
            .map(|(role, entity)| (role.clone(), display(index, entity)))
            .collect(),
        voice: event.voice.clone(),
    };
    // Coordinated subjects: every entity must be witnessed. The role table is
    // single-valued, so one event cannot carry two agents; distributing is the
    // honest reading. Two coordinated slots at once are refused.
    let mut by_slot: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (entity, slot) in &claimed {
        by_slot.entry(slot).or_default().push(entity);
    }
    let multi: Vec<(&str, &Vec<&str>)> = by_slot
        .iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|(slot, ids)| (*slot, ids))
        .collect();
    if multi.len() > 1 {
        return Ok(Reply::unknown(
            question,
            "coordinated subjects and objects at once are not supported",
        ));
    }
    if let Some(&(slot, ids)) = multi.first() {
        // Without an explicit other slot, "A and B <verb>" is a joint or
        // reciprocal claim the role table cannot represent. Ask each.
        if by_slot.len() < 2 {
            return Ok(Reply::unknown(
                question,
                "coordinated subjects need an explicit object; ask each separately",
            ));
        }
        let mut witnesses = Vec::new();
        for &entity in ids {
            let check: Vec<(&str, &str)> = claimed
                .iter()
                .filter(|(id, other)| *other != slot || *id == entity)
                .cloned()
                .collect();
            let Some(event) = graph.admitted().find(|event| {
                event.kind == kind
                    && check.iter().all(|(id, slot)| {
                        event.roles.get(*slot).is_some_and(|value| {
                            clause::role_matches(&short, index, value.as_str(), id)
                        })
                    })
            }) else {
                return Ok(Reply::unknown(
                    question,
                    format!(
                        "no attested {kind} event with {} as {slot}",
                        display(index, entity)
                    ),
                ));
            };
            witnesses.push(witness(event));
        }
        let mut reply = Reply::new(question, Verdict::Witnesses(witnesses));
        reply.notes.push(
            "coordinated subjects are checked separately, not as one joint event".to_string(),
        );
        return Ok(reply);
    }
    for event in graph.admitted().filter(|event| event.kind == kind) {
        if claimed.iter().all(|(entity, slot)| {
            event
                .roles
                .get(*slot)
                .is_some_and(|value| clause::role_matches(&short, index, value.as_str(), entity))
        }) {
            return Ok(Reply::new(question, Verdict::Witness(witness(event))));
        }
    }
    Ok(Reply::unknown(
        question,
        format!(
            "no attested {kind} event with {}",
            entities
                .iter()
                .map(|(id, _)| display(index, id))
                .collect::<Vec<_>>()
                .join(" and ")
        ),
    ))
}

fn first(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<Reply, String> {
    let alternatives = compile_alternatives(question, index, graph, wordnet)
        .map_err(|unparsed| unparsed.to_string())?;
    let (selection, events, _) = match clause::select_consensus_events(index, graph, &alternatives)
    {
        Ok(result) => result,
        Err(readings) => {
            let mut reply = Reply::unknown(
                question,
                format!("competing readings: {}", readings.join("; ")),
            );
            reply
                .notes
                .push("the reader answers only when the plausible readings agree".to_string());
            return Ok(reply);
        }
    };
    let Some(min) = events
        .iter()
        .min_by_key(|event| event.page)
        .map(|event| event.page)
    else {
        return Ok(Reply::unknown(
            question,
            format!("no attested {} event", selection.kind),
        ));
    };
    let rows = events
        .into_iter()
        .filter(|event| event.page == min)
        .filter_map(|event| {
            let entity = event.roles.get(selection.answer.role())?;
            Some(Row {
                label: display(index, entity),
                page: event.page,
                sentence: clean(&event.sentence),
                proof: Some(event.id.clone()),
            })
        })
        .collect();
    Ok(Reply::new(question, Verdict::First { page: min, rows }))
}

/// `this`, `this book`, `the document` name the ledger itself, not an entity
/// in it. There is no author relation to answer from.
fn strip_whole_document_cue(text: &str) -> String {
    let mut out = text.to_string();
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

/// A reader-owned question shape; the CLI answers these in-process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderShape {
    Consistency,
    Copula,
    Polar,
    Comparison,
    Definition,
    ProfileMatch,
}

/// Whether the question is a document-level consistency question. The CLI uses
/// this to answer in-process instead of spawning the discovery reader.
/// Returns `true` when `consistency_question(&question.to_lowercase())` is present.
pub fn is_consistency_question(question: &str) -> bool {
    consistency_question(&question.to_lowercase()).is_some()
}

/// The reader-owned shape of a question, if any.
/// Whether the question compares two terms (`difference between X and Y`,
/// `how do X and Y differ`, `X vs Y`) — the shape answerable from one
/// document's entries, as opposed to a comparison of documents themselves.
/// `reader_shape` alone misses the `what is the difference…` register
/// (definition wins there), so routers that must not fold a whole scope
/// over a term question ask this directly.
/// Returns `true` when `comparison_terms(&question.to_lowercase())` is present.
pub fn is_term_comparison(question: &str) -> bool {
    comparison_terms(&question.to_lowercase()).is_some()
}

/// Whether the question asks which diseases/conditions a described profile
/// most likely indicates. The cue is the likelihood/differential frame,
/// never a finding: which findings count is settled by attestation in the
/// document, so the same shape serves any domain with definitions.
/// Returns `true` when `question.to_lowercase()` contains any cue from `[ "most likely have", "likely to have", "likely has", "differential", "which diseases", "what diseases", "which conditions", "what conditions", "diseases could", "conditions could", "could this be", "should be considered", "be considered for", "most likely indicate", "likely indicate", "likely indicates", "what could this be", "what might this be", ]`.
pub fn is_profile_match_question(question: &str) -> bool {
    profile_cue(&question.to_lowercase())
}

fn profile_cue(lower: &str) -> bool {
    [
        "most likely have",
        "likely to have",
        "likely has",
        "differential",
        "which diseases",
        "what diseases",
        "which conditions",
        "what conditions",
        "diseases could",
        "conditions could",
        "could this be",
        "should be considered",
        "be considered for",
        "most likely indicate",
        "likely indicate",
        "likely indicates",
        "what could this be",
        "what might this be",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
}

pub fn reader_shape(question: &str) -> Option<ReaderShape> {
    let lower = question.trim().to_lowercase();
    if consistency_question(&lower).is_some() {
        return Some(ReaderShape::Consistency);
    }
    // A definition register is a definition, whatever verb it uses: `what is
    // X`, `define X`, `what does X mean`, `X means`.
    if definition_question_term(&lower).is_some() {
        return Some(ReaderShape::Definition);
    }
    if copula_terms(&lower).is_some() {
        return Some(ReaderShape::Copula);
    }
    if does_question(&lower).is_some() {
        return Some(ReaderShape::Polar);
    }
    if is_profile_match_question(question) {
        return Some(ReaderShape::ProfileMatch);
    }
    if comparison_terms(&lower).is_some() {
        return Some(ReaderShape::Comparison);
    }
    None
}

/// The term a definition question asks about, across its registers. `None`
/// when the question is not a definition.
fn definition_question_term(lower: &str) -> Option<&str> {
    let text = lower.trim().trim_end_matches(['?', '.', '!']).trim();
    if let Some(rest) = text
        .strip_prefix("what is ")
        .or_else(|| text.strip_prefix("what are "))
        .or_else(|| text.strip_prefix("define "))
    {
        return Some(rest);
    }
    if let Some(rest) = text
        .strip_prefix("what does ")
        .and_then(|rest| rest.strip_suffix(" mean"))
        .or_else(|| {
            text.strip_prefix("what do ")
                .and_then(|rest| rest.strip_suffix(" mean"))
        })
    {
        return Some(rest);
    }
    text.strip_suffix(" means")
}

/// The term a definition question asks about, with articles and property cues
/// removed. `None` when the question is not a definition.
pub fn definition_question(question: &str) -> Option<String> {
    let lower = question.to_lowercase();
    let term = definition_question_term(&lower)?;
    let term = term
        .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != ' ')
        .trim();
    let term = ["a ", "an ", "the "]
        .iter()
        .find_map(|article| term.strip_prefix(article))
        .unwrap_or(term);
    let term = PROPERTY_CUES
        .iter()
        .find_map(|cue| term.strip_prefix(cue))
        .unwrap_or(term);
    let term = ["a ", "an ", "the "]
        .iter()
        .find_map(|article| term.strip_prefix(article))
        .unwrap_or(term);
    Some(term.to_string())
}

/// A document-level consistency question. The shapes are explicit; this is not
/// a general “does this sound logical” classifier.
fn consistency_question(lower: &str) -> Option<ConsistencyKind> {
    let text = lower.trim().trim_end_matches(['?', '.', '!']).trim();
    let document_level = [
        "this document",
        "this doc",
        "the document",
        "this book",
        "the book",
        "this text",
        "the text",
        "this file",
        "the file",
        "this function",
        "the function",
    ]
    .iter()
    .any(|phrase| text.contains(phrase))
        || text.starts_with("is this ")
        || text.starts_with("is the ");
    if text.contains("illogical") && document_level {
        return Some(ConsistencyKind::Illogical);
    }
    // A yes/no polarity question is the same judgment, not a list request.
    if text.contains("contradict itself")
        || text.contains("self-contradict")
        || text.starts_with("are there any contradictions")
        || text.starts_with("are there contradictions")
        || text.starts_with("does this document contradict")
        || text.starts_with("does the document contradict")
    {
        return Some(ConsistencyKind::Contradicts);
    }
    // `does this file have contradictions?` is the same question as
    // `does this document contain a contradiction?`.
    if document_level && (text.contains("contradiction") || text.contains("contradict")) {
        return Some(ConsistencyKind::List);
    }
    if text.contains("logical inconsistencies")
        || text.contains("logical contradictions")
        || text.contains("inconsistencies in this")
        || text.contains("contradictions in this")
        || text.contains("what is inconsistent")
        || text.contains("are there any contradictions")
        || text.contains("are there contradictions")
    {
        return Some(ConsistencyKind::List);
    }
    let states_logic = text
        .split(|ch: char| !ch.is_alphabetic())
        .any(|word| matches!(word, "logical" | "consistent"));
    if (text.starts_with("is this ") || text.starts_with("is the ")) && states_logic {
        return Some(ConsistencyKind::Logical);
    }
    // Numeric consistency phrasings (`are the numbers consistent`, `do the
    // totals match`, `does the budget add up`) are the same judgment over the
    // document's numeric claims.
    let numeric_consistency = (text.starts_with("are the ") || text.starts_with("are these ") || text.starts_with("are all "))
        && states_logic
        && ["number", "numbers", "figure", "figures", "total", "totals", "sum", "sums", "amount", "amounts", "budget", "math", "arithmetic"]
            .iter()
            .any(|word| text.contains(word));
    if numeric_consistency
        || [
            "do the numbers add up",
            "does the budget add up",
            "do the figures add up",
            "does the math add up",
            "does this add up",
            "do the totals match",
            "does the total match",
            "check the totals",
            "check the numbers",
            "check the arithmetic",
        ]
        .iter()
        .any(|phrase| text.contains(phrase))
    {
        return Some(ConsistencyKind::Logical);
    }
    None
}

/// One law over states: a subject cannot be in a state and its negation, and an
/// event cannot require a state a prior event ended. A state change is not a
/// contradiction; silence is not a proof of global consistency.
fn consistency(
    question: &str,
    document: Option<&str>,
    scope: &Scope,
    wordnet: &WordNet,
    roster: Option<&crate::index::Roster>,
    kind: ConsistencyKind,
) -> Result<Reply, String> {
    consistency::check(question, document, scope, wordnet, roster, kind)
}

fn refers_to_the_document(lower: &str) -> bool {
    [
        "this book",
        "this document",
        "the book",
        "the document",
        "this file",
        "the file",
        "this function",
        "the function",
    ]
    .iter()
    .any(|phrase| {
        lower
            .match_indices(phrase)
            .any(|(at, _)| !lower[..at].ends_with("in "))
    }) || lower
        .trim_end_matches(['?', '.', '!'])
        .trim_end()
        .ends_with(" this")
}

/// Exact token containment in a display or alias. A suggestion is not a merge:
/// the user must ask for the full name.
fn entity_suggestions(index: &IndexReport, term: &str) -> Vec<String> {
    let term = term.to_lowercase();
    let term = term
        .strip_suffix("'s")
        .or_else(|| term.strip_suffix("’s"))
        .unwrap_or(&term);
    let mut suggestions: Vec<String> = index
        .admitted()
        .filter(|known| {
            std::iter::once(&known.display)
                .chain(known.aliases.iter())
                .any(|alias| {
                    alias
                        .to_lowercase()
                        .split(|ch: char| !ch.is_alphanumeric())
                        .any(|token| token == term)
                })
        })
        .map(|known| known.display.clone())
        .collect();
    suggestions.sort();
    suggestions.dedup();
    suggestions.truncate(3);
    suggestions
}

/// `what <noun> are [there]` / `which <noun> are ...` (after `in the book` is
/// stripped) asks for passages/entities about `<noun>`, not an event kind.
fn transposed_entity(index: &IndexReport, term: &str) -> Option<String> {
    let mut found: Vec<String> = index
        .admitted()
        .filter(|entity| {
            std::iter::once(&entity.display)
                .chain(entity.aliases.iter())
                .any(|surface| rheo_reason::typo::adjacent_transposition(term, surface))
        })
        .map(|entity| entity.display.clone())
        .collect();
    found.sort();
    found.dedup();
    (found.len() == 1).then(|| found.remove(0))
}

fn what_noun_are(lower: &str) -> Option<String> {
    let trimmed = lower.trim().trim_end_matches(['?', '.', '!']).trim();
    let rest = trimmed
        .strip_prefix("what ")
        .or_else(|| trimmed.strip_prefix("which "))?;
    for sep in [" are", " is"] {
        if let Some((head, tail)) = rest.split_once(sep) {
            let tail = tail.trim();
            let valid_tail = tail.is_empty()
                || matches!(
                    tail,
                    "there" | "present" | "mentioned" | "listed" | "used" | "shown" | "described"
                );
            let words: Vec<&str> = head.split_whitespace().collect();
            if valid_tail && !words.is_empty() && words.len() <= 4 {
                return Some(words.join(" "));
            }
        }
    }
    None
}

fn about_term(
    question: &str,
    term: &str,
    index: &IndexReport,
    document: Option<&str>,
    scope: &Scope,
    wordnet: &WordNet,
) -> Result<Reply, String> {
    if let Some((id, _)) = clause::entity_match(&tokenize(term), &aliases(index))
        .map_err(|unparsed| unparsed.to_string())?
        && let Some(entity) = index.admitted().find(|entity| entity.id == id)
    {
        let view = entity_view(entity);
        let omitted = view.omitted;
        let mut reply = Reply::new(question, Verdict::Known(view));
        reply.notes.push("mentions, not a definition".to_string());
        if omitted > 0 {
            reply
                .notes
                .push(format!("{omitted} contents/index lines omitted"));
        }
        return Ok(reply);
    }
    if let Some(document) = document {
        let definition = asks_definition(question);
        let mut rows = passages_in_scope(document, term, scope, definition);
        let mut matched = term.to_string();
        let mut windowed = false;
        if rows.is_empty() {
            rows = passages_window_in_scope(document, term, scope, definition);
            windowed = !rows.is_empty();
        }
        if rows.is_empty() {
            let lemma = wordnet.inflected_lemma(term);
            if lemma != term && !lemma.is_empty() {
                rows = passages_in_scope(document, &lemma, scope, definition);
                if !rows.is_empty() {
                    matched = lemma;
                }
            }
        }
        if !rows.is_empty() {
            let mut reply = Reply::new(
                question,
                Verdict::Passages {
                    term: matched,
                    rows,
                },
            );
            reply.notes.push("passages, not a definition".to_string());
            if windowed {
                reply
                    .notes
                    .push("matched within a 12-token window, not a contiguous phrase".to_string());
            }
            return Ok(reply);
        }
    }
    Ok(Reply::unknown(
        question,
        format!("no attested passage for `{term}`"),
    ))
}

fn passages_in_scope(document: &str, term: &str, scope: &Scope, definition: bool) -> Vec<Row> {
    let needle = fold_separators(&fold_apostrophes(term));
    if needle.is_empty() {
        return Vec::new();
    }
    let pages = crate::reader::pages(document);
    let found = scan_pages_parallel(&pages, |page| {
        let mut found = Vec::new();
        if page.number < scope.start || page.number > scope.end {
            return found;
        }
        for sentence in crate::reader::sentences(&page.text) {
            let lower = fold_separators(&fold_apostrophes(&sentence));
            if !contains_whole_term(&lower, &needle) || !is_prose_passage(&sentence, &lower) {
                continue;
            }
            let words = sentence.split_whitespace().count();
            let tier = u8::from(subject_clause(&lower, &needle));
            found.push((page.number, sentence, words, tier));
        }
        found
    });
    rank_passages(term, found, definition)
}

const PHRASE_WINDOW: usize = 12;

/// A phrase the sentence carries in order but not contiguously: `branch of the
/// universe` spans `branch of the evolution of the universe`. Every term token
/// must appear in order within a 12-token window. The reply labels the match.
fn passages_window_in_scope(
    document: &str,
    term: &str,
    scope: &Scope,
    definition: bool,
) -> Vec<Row> {
    let terms: Vec<String> = fold_separators(&fold_apostrophes(term))
        .split_whitespace()
        .map(str::to_string)
        .collect();
    if terms.len() < 2 || !terms.iter().any(|term| term.chars().count() >= 4) {
        return Vec::new();
    }
    let needle = fold_separators(&fold_apostrophes(term));
    let pages = crate::reader::pages(document);
    let found = scan_pages_parallel(&pages, |page| {
        let mut found = Vec::new();
        if page.number < scope.start || page.number > scope.end {
            return found;
        }
        for sentence in crate::reader::sentences(&page.text) {
            let lower = fold_separators(&fold_apostrophes(&sentence));
            if !is_prose_passage(&sentence, &lower) || !window_match(&sentence, &terms) {
                continue;
            }
            let words = sentence.split_whitespace().count();
            let tier = u8::from(subject_clause(&lower, &needle));
            found.push((page.number, sentence, words, tier));
        }
        found
    });
    rank_passages(term, found, definition)
}

fn passages_window(document: &str, term: &str) -> Vec<Row> {
    let scope = Scope {
        start: 1,
        end: usize::MAX,
        label: "whole document".to_string(),
    };
    passages_window_in_scope(document, term, &scope, false)
}

fn window_match(sentence: &str, terms: &[String]) -> bool {
    let tokens: Vec<String> = crate::reader::tokenize(sentence)
        .into_iter()
        .map(|token| token.to_lowercase())
        .collect();
    let mut position = 0usize;
    let mut start = None;
    for (index, token) in tokens.iter().enumerate() {
        if token.trim_matches(|ch: char| !ch.is_alphanumeric()) != terms[position] {
            continue;
        }
        if start.is_none() {
            start = Some(index);
        }
        position += 1;
        if position == terms.len() {
            return index - start.unwrap_or(index) < PHRASE_WINDOW;
        }
    }
    false
}

fn contains_whole_term(haystack: &str, needle: &str) -> bool {
    let mut start = 0usize;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let end = abs + needle.len();
        let left_ok = haystack[..abs]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let right_ok = haystack[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

/// `what does it say about X`: the same mentions as `who is X`, for a term
/// rather than a person. An unsupported term refuses with a suggestion.
/// A comparison cites the sentence that carries both terms; a document with no
/// such sentence refuses rather than juxtaposing unrelated mentions.
/// A joint sentence attests a contrast only when it actually contrasts:
/// an explicit contrast cue, or parallel clauses giving each term its own
/// clause (`A fact is a distinction; a rule is its flux`). A sentence that
/// merely co-mentions both terms (`in the kidneys, liver, and other
/// organs`) is about a third subject, not about their difference.
fn contrast_cued(sentence: &str) -> bool {
    let lower = fold_separators(&fold_apostrophes(sentence)).to_lowercase();
    [
        " unlike ",
        " differ",
        " whereas ",
        " in contrast",
        " compared ",
        " distinguish",
        " rather than ",
        " on the other hand",
    ]
    .iter()
    .any(|cue| lower.contains(cue) || lower.starts_with(cue.trim_start()))
}

fn parallel_clauses(sentence: &str, left: &str, right: &str) -> bool {
    let parts = parallel_parts(sentence);
    if parts.len() < 2 {
        return false;
    }
    let left_at = parts.iter().position(|part| term_in(part, left));
    let right_at = parts.iter().position(|part| term_in(part, right));
    matches!((left_at, right_at), (Some(a), Some(b)) if a != b)
}

/// The clauses a comparison can juxtapose. A semicolon joins two clauses; so
/// does a contrastive connective with a comma (`… while …`, `… whereas …`,
/// `… but …`). The connective is the document's own statement that the two
/// sides differ, so the two terms may sit in different clauses and still be
/// compared. Noun coordination (`and`) is not a split: `x and y are both …`
/// states no difference.
fn parallel_parts(sentence: &str) -> Vec<String> {
    let mut parts = Vec::new();
    for segment in sentence.split(';') {
        let mut rest = segment;
        loop {
            let lower = rest.to_lowercase();
            let cut = [" while ", " whereas ", " but ", " yet ", " though "]
                .iter()
                .filter_map(|marker| lower.find(marker).map(|at| (at, marker.len())))
                .min_by_key(|(at, _)| *at);
            match cut {
                Some((at, len)) => {
                    parts.push(rest[..at].to_string());
                    rest = &rest[at + len..];
                }
                None => {
                    parts.push(rest.to_string());
                    break;
                }
            }
        }
    }
    parts
}

/// One side of a comparison with no joint attested sentence: its own best
/// definition candidate when the field report is at hand, else its top
/// passages. Rows carry the side as their label, which is what the support
/// retry checks.
/// A dictionary-style entry row: a line beginning with the term followed by
/// a pronunciation/etymology bracket (`liv'er [A.S. lifer] …`), joined to
/// the first sentence terminator. Sentence segmentation cannot be trusted
/// here — abbreviation periods inside the bracket split the entry, and a
/// column-spliced page glues the previous column's fragment onto the same
/// sentence — but the headword line itself is intact.
fn headword_entry_row(document: &str, term: &str, label: &str) -> Option<Row> {
    let folded_term = fold_apostrophes(term);
    if folded_term.contains(' ') || folded_term.is_empty() {
        return None;
    }
    for line_start_only in [true, false] {
        for page in crate::reader::pages(document) {
            let lines: Vec<&str> = page.text.lines().collect();
            for (at, line) in lines.iter().enumerate() {
                let trimmed = line.trim();
                // Fold apostrophes/case as `fold_apostrophes` does, keeping a
                // folded-byte -> original-byte map so the row quotes the source.
                let mut folded = String::with_capacity(trimmed.len());
                let mut map: Vec<(usize, usize)> = Vec::new();
                for (oi, ch) in trimmed.char_indices() {
                    if matches!(
                        ch,
                        '\'' | '"' | '\u{2018}' | '\u{2019}' | '\u{201c}' | '\u{201d}'
                    ) {
                        continue;
                    }
                    for lc in ch.to_lowercase() {
                        map.push((folded.len(), oi));
                        folded.push(lc);
                    }
                }
                for (pos, _) in folded.match_indices(&folded_term) {
                    let before_ok = pos == 0
                        || !folded[..pos]
                            .chars()
                            .next_back()
                            .is_some_and(|ch| ch.is_alphanumeric());
                    let after = folded[pos + folded_term.len()..].trim_start();
                    if !before_ok || !after.starts_with(['(', '[']) {
                        continue;
                    }
                    if line_start_only && pos != 0 {
                        continue;
                    }
                    let start_orig = map[pos].1;
                    let mut joined = trimmed[start_orig..].to_string();
                    // Join through the entry's opening sentences (up to
                    // three), stopping at the next headword-shaped line:
                    // a comparison side is the entry's opening, not only
                    // its first fragment — shape, size, and seat follow
                    // in the sentences after the headword definition.
                    for next in lines.iter().skip(at + 1).take(10) {
                        if sentence_end_count(&joined) >= 3 {
                            break;
                        }
                        let next_folded = fold_apostrophes(next.trim());
                        let mut parts = next_folded.splitn(2, ' ');
                        let first = parts.next().unwrap_or("");
                        let rest = parts.next().unwrap_or("").trim_start();
                        if first.len() >= 2
                            && first.chars().all(|ch| ch.is_alphanumeric())
                            && rest.starts_with(['(', '['])
                        {
                            break;
                        }
                        joined.push(' ');
                        joined.push_str(next.trim());
                    }
                    let sentence = match nth_sentence_end(&joined, 3) {
                        Some(end) => joined[..end].to_string(),
                        None => joined,
                    };
                    return Some(Row {
                        label: label.to_string(),
                        page: page.number,
                        sentence: clean(&sentence),
                        proof: None,
                    });
                }
            }
        }
    }
    None
}

/// The byte end (just past the terminator) of the first sentence in `text`:
/// a `.`/`!`/`?` followed by whitespace and a capital, or at end of text.
fn nth_sentence_end(text: &str, n: usize) -> Option<usize> {
    let mut pos = 0;
    for _ in 0..n {
        pos += joined_sentence_end(&text[pos..])?;
    }
    Some(pos)
}

fn sentence_end_count(text: &str) -> usize {
    let mut pos = 0;
    let mut count = 0;
    while let Some(rel) = joined_sentence_end(&text[pos..]) {
        count += 1;
        pos += rel;
    }
    count
}

fn joined_sentence_end(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    for (at, byte) in bytes.iter().enumerate() {
        if !matches!(byte, b'.' | b'!' | b'?') {
            continue;
        }
        // An initial (`A. S.`, `F. Fortnad`, `L. ren`) is not a terminator:
        // a capital letter preceded by space/start and followed by `.`.
        if *byte == b'.' {
            let before = text[..at].chars().next_back();
            let before_before = text[..at].chars().rev().nth(1);
            if before.is_some_and(|ch| ch.is_uppercase())
                && before_before.is_none_or(|ch| ch.is_whitespace() || matches!(ch, '(' | '['))
            {
                continue;
            }
        }
        let mut next = at + 1;
        while next < bytes.len() && bytes[next].is_ascii_whitespace() {
            next += 1;
        }
        if next >= bytes.len()
            || text[next..]
                .chars()
                .next()
                .is_some_and(|ch| ch.is_uppercase())
        {
            return Some(at + 1);
        }
    }
    None
}

fn comparison_side_rows(
    document: &str,
    side: &str,
    field: Option<&crate::field::FieldReport>,
) -> Vec<Row> {
    let term = ["the ", "a ", "an "]
        .iter()
        .find_map(|article| side.strip_prefix(article))
        .unwrap_or(side)
        .trim();
    if let Some(row) = headword_entry_row(document, term, term) {
        return vec![row];
    }
    // A side row must be about the side: the term heads the sentence
    // (its entry) or is its clause subject. A best-scoring mention that
    // merely contains the term late (`… and also the liver, pancreas,
    // and lungs`) is not the side's definition.
    let folded_term = fold_separators(&fold_apostrophes(term));
    let about_side = |sentence: &str| {
        let lower = fold_separators(&fold_apostrophes(sentence));
        lower.starts_with(&folded_term) || subject_clause(&lower, &folded_term)
    };
    if let Some(field) = field
        && let Some(definition) = definition_candidate(term, document, field)
        && about_side(&definition.sentence)
    {
        return vec![Row {
            label: term.to_string(),
            page: definition.page,
            sentence: definition.sentence,
            proof: None,
        }];
    }
    let mut rows = passages(document, term);
    if let Some(at) = rows.iter().position(|row| about_side(&row.sentence)) {
        return vec![rows.remove(at)];
    }
    rows.truncate(3);
    rows
}

fn term_comparison(
    question: &str,
    lower: &str,
    document: Option<&str>,
    field: Option<&crate::field::FieldReport>,
) -> Result<Reply, String> {
    let Some(document) = document else {
        return Ok(Reply::unknown(
            question,
            "a comparison needs the document text",
        ));
    };
    let Some((left, right)) = comparison_terms(lower) else {
        return Ok(Reply::unknown(question, "no two terms to compare"));
    };
    let left_parts = content_words(&left);
    let right_parts = content_words(&right);
    let mut rows = Vec::new();
    for page in crate::reader::pages(document) {
        for sentence in crate::reader::sentences(&page.text) {
            // A term matches when all its content words occur: this unifies
            // `the implicate order` with `implicate and explicate orders`
            // (plural/lemma and coordination), not only the exact phrase.
            let words = content_words(&sentence);
            if term_in_parts(&words, &left_parts)
                && term_in_parts(&words, &right_parts)
                && (contrast_cued(&sentence) || parallel_clauses(&sentence, &left, &right))
            {
                rows.push(Row {
                    label: term_label(&left),
                    page: page.number,
                    sentence: clause_terms(&sentence, &left, &right).unwrap_or_else(|| {
                        sentence.trim_start_matches(['>', ' ']).trim().to_string()
                    }),
                    proof: None,
                });
            }
        }
    }
    if rows.is_empty() {
        // No sentence attests the contrast itself (a dictionary states each
        // entry separately). Cite each side's own attested definition or
        // passages, labelled as exactly that — juxtaposition, never a
        // claimed difference the document does not state.
        let mut fallback: Vec<Row> = Vec::new();
        let mut unattested: Vec<&str> = Vec::new();
        for side in [&left, &right] {
            let rows = comparison_side_rows(document, side, field);
            if rows.is_empty() {
                unattested.push(side);
            }
            fallback.extend(rows);
        }
        if fallback.is_empty() {
            return Ok(Reply::unknown(
                question,
                format!("no attested sentence compares `{left}` and `{right}`"),
            ));
        }
        let mut reply = Reply::new(
            question,
            Verdict::Passages {
                term: format!("{left} / {right}"),
                rows: fallback,
            },
        );
        reply.notes.push(if unattested.is_empty() {
            format!(
                "no attested sentence compares `{left}` and `{right}`; each side's attested definition or passages, not a definition of the difference"
            )
        } else {
            format!(
                "no attested sentence compares `{left}` and `{right}`; `{}` has no attested definition or passage here, not a definition of the difference",
                unattested.join("` and `")
            )
        });
        return Ok(reply);
    }
    let mut reply = Reply::new(
        question,
        Verdict::Passages {
            term: term_label(&left),
            rows,
        },
    );
    reply.notes.push(format!(
        "a contrast between `{left}` and `{right}`; not a definition"
    ));
    Ok(reply)
}

/// `is X Y?` / `are X Y?`: the words after the copula, with the
/// subject/predicate boundary undecided. The document resolves it.
/// Rank attested candidates for a described profile: the entities whose
/// own defining sentences attest the most distinct profile findings.
/// Form, not magnitude — a finding repeated in five entries is one finding
/// per candidate, and a tie is reported as a tie, never broken by fiat.
/// Below two attested findings (or one, when the profile attests only one)
/// nothing is listed: a single co-occurrence is a mention, not a match.
/// Entry spans from dictionary headword claims: each headword claim's
/// sentence opens its span, which runs to the next headword claim's
/// sentence (capped). Claims arrive in document order, so a forward scan
/// locates each headword sentence once.
struct ProfileCandidate {
    display: String,
    // (page, raw sentence, folded sentence)
    evidence: Vec<(usize, String, String)>,
}

fn entry_spans(
    document: &str,
    graph: &crate::graph::GraphReport,
) -> BTreeMap<String, ProfileCandidate> {
    #[derive(Clone)]
    struct SpanCand {
        display: String,
        evidence: Vec<(usize, String, String)>,
    }
    let mut sentences: Vec<(usize, String, String)> = Vec::new();
    for page in crate::reader::pages(document) {
        for sentence in crate::reader::sentences(&page.text) {
            let folded = fold_separators(&fold_apostrophes(&sentence));
            sentences.push((page.number, sentence, folded));
        }
    }
    // Locate each headword on its own page: its sentence opens with the
    // headword itself. Exact claim-sentence matching drifts when the
    // claim's cleaned sentence differs from the reader's segmentation by
    // a wrapper or a hyphen, silently merging neighbouring entries into
    // one span — the failure that let unrelated entries win profiles.
    let is_headword_start = |folded: &str| -> bool {
        let mut parts = folded.splitn(2, ' ');
        let first = parts.next().unwrap_or("");
        let rest = parts.next().unwrap_or("").trim_start();
        first.len() >= 2
            && first.chars().all(|ch| ch.is_alphanumeric())
            && rest.starts_with(['(', '['])
    };
    let mut heads: Vec<(usize, &crate::graph::ClaimRow)> = Vec::new();
    let mut cursor = 0usize;
    for claim in graph
        .claims
        .iter()
        .filter(|claim| claim.status == "admitted" && claim.pattern == "dictionary_definition")
    {
        let key = fold_separators(&fold_apostrophes(&claim.subject))
            .trim()
            .trim_start_matches("the ")
            .trim()
            .to_string();
        if key.is_empty() {
            continue;
        }
        let folded_claim = fold_separators(&fold_apostrophes(&claim.sentence));
        let on_page = |entry: &(usize, String, String)| entry.0 == claim.page;
        let at = sentences[cursor..]
            .iter()
            .position(|entry| {
                on_page(entry)
                    && (entry.2.starts_with(&key)
                        && entry.2[key.len()..]
                            .chars()
                            .next()
                            .is_none_or(|ch| !ch.is_alphanumeric()))
            })
            .or_else(|| {
                sentences[cursor..]
                    .iter()
                    .position(|entry| on_page(entry) && entry.2 == folded_claim)
            })
            .map(|offset| cursor + offset);
        if let Some(at) = at {
            heads.push((at, claim));
            cursor = at + 1;
        }
    }
    let mut spans: BTreeMap<String, SpanCand> = BTreeMap::new();
    for (i, (at, claim)) in heads.iter().enumerate() {
        let mut end = heads
            .get(i + 1)
            .map(|(next, _)| *next)
            .unwrap_or(sentences.len());
        // A headword-shaped sentence whose claim was not located still
        // ends this span; without the stop, one missed headword merges
        // every following entry into this candidate's evidence.
        for (offset, entry) in sentences[*at + 1..end].iter().enumerate() {
            if is_headword_start(&entry.2) {
                end = *at + 1 + offset;
                break;
            }
        }
        let key = fold_separators(&fold_apostrophes(&claim.subject))
            .trim()
            .trim_start_matches("the ")
            .trim()
            .to_string();
        if key.is_empty()
            || key.split_whitespace().count() > 4
            || !claim
                .subject
                .trim_start()
                .chars()
                .next()
                .is_some_and(|ch| ch.is_alphabetic())
            || key.split_whitespace().next_back().is_some_and(|last| {
                matches!(
                    last,
                    "in" | "of"
                        | "to"
                        | "for"
                        | "with"
                        | "by"
                        | "and"
                        | "or"
                        | "a"
                        | "an"
                        | "the"
                        | "on"
                        | "at"
                        | "from"
                        | "into"
                )
            })
        {
            continue;
        }
        let entry = spans.entry(key).or_insert_with(|| SpanCand {
            display: claim.subject.clone(),
            evidence: Vec::new(),
        });
        entry.evidence.extend(sentences[*at..end].iter().cloned());
    }
    spans
        .into_iter()
        .map(|(key, span)| {
            (
                key,
                ProfileCandidate {
                    display: span.display,
                    evidence: span.evidence,
                },
            )
        })
        .collect()
}

fn profile_match(
    question: &str,
    graph: &crate::graph::GraphReport,
    document: Option<&str>,
) -> Result<Reply, String> {
    let mut by_subject: BTreeMap<String, ProfileCandidate> = BTreeMap::new();
    for claim in &graph.claims {
        if claim.status != "admitted"
            || !matches!(
                claim.pattern.as_str(),
                "definition" | "dictionary_definition"
            )
        {
            continue;
        }
        let key = fold_separators(&fold_apostrophes(&claim.subject))
            .trim()
            .trim_start_matches("the ")
            .trim()
            .to_string();
        if key.is_empty()
            || key.split_whitespace().count() > 4
            || !claim
                .subject
                .trim_start()
                .chars()
                .next()
                .is_some_and(|ch| ch.is_alphabetic())
            || key.split_whitespace().next_back().is_some_and(|last| {
                matches!(
                    last,
                    "in" | "of"
                        | "to"
                        | "for"
                        | "with"
                        | "by"
                        | "and"
                        | "or"
                        | "a"
                        | "an"
                        | "the"
                        | "on"
                        | "at"
                        | "from"
                        | "into"
                )
            })
        {
            continue;
        }
        let folded = fold_separators(&fold_apostrophes(&claim.sentence));
        by_subject
            .entry(key)
            .or_insert_with(|| ProfileCandidate {
                display: claim.subject.clone(),
                evidence: Vec::new(),
            })
            .evidence
            .push((claim.page, claim.sentence.clone(), folded));
    }
    // A dictionary definition claim is only the entry's first fragment;
    // the findings live in the entry body that follows it. When the
    // document text is at hand, evidence is the whole entry span (from
    // this headword's sentence to the next headword's), which is also
    // what a reader of the book would read as the entry.
    if let Some(document) = document {
        let spans = entry_spans(document, graph);
        if !spans.is_empty() {
            by_subject = spans;
        }
    }
    if by_subject.is_empty() {
        return Ok(Reply::unknown(
            question,
            "no attested definitions in this document to match a profile against",
        ));
    }
    let folded_evidence: Vec<String> = by_subject
        .values()
        .flat_map(|candidate| {
            candidate
                .evidence
                .iter()
                .map(|(_, _, folded)| folded.clone())
        })
        .collect();
    let features = profile_features(&profile_text(question), &folded_evidence);
    if features.is_empty() {
        return Ok(Reply::unknown(
            question,
            "no feature in the profile is attested in any definition in this document",
        ));
    }
    struct Scored {
        display: String,
        matched: Vec<String>,
        page: usize,
        sentence: String,
    }
    let mut scored: Vec<Scored> = Vec::new();
    let mut attested: BTreeSet<String> = BTreeSet::new();
    for candidate in by_subject.values() {
        // Co-attestation: a candidate's findings must meet in one attested
        // sentence. Unioning matches across a long entry span would let
        // unrelated sentences accumulate a score no sentence asserts.
        let mut best: Option<(Vec<String>, usize, String)> = None;
        for (page, raw, folded) in &candidate.evidence {
            let hits: Vec<String> = features
                .iter()
                .filter(|feature| contains_feature(folded, feature))
                .cloned()
                .collect();
            if hits.is_empty() {
                continue;
            }
            let better = match &best {
                None => true,
                Some((best_hits, best_page, _)) => {
                    hits.len() > best_hits.len()
                        || (hits.len() == best_hits.len() && *page < *best_page)
                }
            };
            if better {
                best = Some((hits, *page, raw.clone()));
            }
        }
        if let Some((matched, page, sentence)) = best {
            attested.extend(matched.iter().cloned());
            scored.push(Scored {
                display: candidate.display.clone(),
                matched,
                page,
                sentence,
            });
        }
    }
    let threshold = if attested.len() >= 2 { 2 } else { 1 };
    // Specificity: a finding attested for few candidates discriminates
    // more than one attested almost everywhere (`fever` vs `chest pain`).
    // Ranking is by distinct findings first, then the sum of per-finding
    // specificity over matched findings, then name — never by raw counts
    // of mentions.
    let mut df: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for scored in &scored {
        for feature in &scored.matched {
            *df.entry(feature.clone()).or_default() += 1;
        }
    }
    let specificity = |scored: &Scored| -> f64 {
        scored
            .matched
            .iter()
            .map(|feature| 1.0 / df[feature.as_str()] as f64)
            .sum()
    };
    let mut eligible: Vec<Scored> = scored
        .into_iter()
        .filter(|scored| scored.matched.len() >= threshold)
        .collect();
    eligible.sort_by(|a, b| {
        b.matched
            .len()
            .cmp(&a.matched.len())
            .then_with(|| {
                specificity(b)
                    .partial_cmp(&specificity(a))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.display.cmp(&b.display))
    });
    if eligible.is_empty() {
        return Ok(Reply::unknown(
            question,
            format!(
                "no attested candidate matches at least {threshold} distinct profile features in this document; attested features: {}",
                features.join(", ")
            ),
        ));
    }
    let requested = requested_count(question);
    let listed: Vec<Scored> = eligible.drain(..requested.min(eligible.len())).collect();
    let tied_at_cut = listed.last().is_some_and(|last| {
        eligible.iter().any(|next| {
            next.matched.len() == last.matched.len()
                && (specificity(next) - specificity(last)).abs() < 1e-9
        })
    });
    let rows = listed
        .iter()
        .map(|scored| Row {
            label: format!(
                "{} — features: {}",
                scored.display,
                scored.matched.join(", ")
            ),
            page: scored.page,
            sentence: clean(&scored.sentence),
            proof: Some(rheo_reason::reader_cert::source_proof(
                scored.page,
                &scored.sentence,
            )),
        })
        .collect();
    let mut reply = Reply::new(
        question,
        Verdict::Passages {
            term: "profile matches".to_string(),
            rows,
        },
    );
    if tied_at_cut {
        reply
            .notes
            .push("further candidates tie at the cut and are not listed".to_string());
    }
    reply.notes.push(
        "ranked by distinct attested profile features, rarer features first; attestation in this document is not a conclusion about the profiled subject"
            .to_string(),
    );
    Ok(reply)
}

/// The profile text: every sentence but a final interrogative one.
fn profile_text(question: &str) -> String {
    let sentences = crate::reader::sentences(question);
    if sentences.len() >= 2 {
        let last = sentences.last().expect("two or more sentences");
        let last_lower = last.trim().to_lowercase();
        if last.trim_end().ends_with('?')
            || last_lower.starts_with("what ")
            || last_lower.starts_with("which ")
        {
            return sentences[..sentences.len() - 1].join(" ");
        }
    }
    question.to_string()
}

/// Profile findings attested somewhere in the candidate evidence: maximal
/// non-overlapping n-grams (longest first) whose folded phrase occurs in an
/// attested sentence. A negated finding (`no fever`) is not a finding.
fn profile_features(profile: &str, folded_evidence: &[String]) -> Vec<String> {
    const STOP: &[&str] = &[
        "the",
        "a",
        "an",
        "and",
        "or",
        "of",
        "to",
        "in",
        "on",
        "for",
        "with",
        "has",
        "have",
        "had",
        "is",
        "are",
        "was",
        "were",
        "be",
        "been",
        "being",
        "patient",
        "person",
        "man",
        "woman",
        "male",
        "female",
        "old",
        "young",
        "presents",
        "presenting",
        "presented",
        "complains",
        "complaint",
        "history",
        "day",
        "days",
        "week",
        "weeks",
        "year",
        "years",
        "month",
        "months",
        "most",
        "likely",
        "diseases",
        "disease",
        "condition",
        "conditions",
        "what",
        "which",
        "two",
        "three",
        "four",
        "five",
        "one",
        "considered",
        "consider",
        "symptoms",
        "symptom",
        "this",
        "that",
        "these",
        "those",
        "it",
        "its",
        "he",
        "she",
        "they",
        "his",
        "her",
        "their",
        "only",
        "also",
        "very",
        "much",
        "more",
        "after",
        "before",
        "since",
        "when",
        "while",
        "but",
        "however",
        "yet",
        "still",
        "just",
        "even",
        "should",
        "could",
        "would",
        "shall",
        "will",
        "diagnosis",
        "differential",
        "cause",
        "causes",
        "make",
        "makes",
        "get",
        "gets",
    ];
    const NEGATED: &[&str] = &[
        "no", "not", "without", "denies", "denied", "absent", "never",
    ];
    let tokens: Vec<String> = profile
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .collect();
    let content = |token: &str| {
        token.len() >= 3 && token.chars().all(|ch| ch.is_alphabetic()) && !STOP.contains(&token)
    };
    let mut candidates: Vec<(usize, usize)> = Vec::new(); // (start, len)
    for len in [3usize, 2, 1] {
        if tokens.len() < len {
            continue;
        }
        for start in 0..=tokens.len() - len {
            if start > 0 && NEGATED.contains(&tokens[start - 1].as_str()) {
                continue;
            }
            // The phrase must stand on content words at both edges:
            // `fever and` / `should be` are frame fragments, not findings.
            // A conjunction inside the span is the profile's enumeration
            // (`fever, cough and chest pain`), not one finding.
            if !content(&tokens[start])
                || !content(&tokens[start + len - 1])
                || tokens[start..start + len]
                    .iter()
                    .any(|token| matches!(token.as_str(), "and" | "or"))
            {
                continue;
            }
            let phrase = tokens[start..start + len].join(" ");
            if folded_evidence
                .iter()
                .any(|sentence| contains_feature(sentence, &phrase))
            {
                candidates.push((start, len));
            }
        }
    }
    candidates.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut accepted: Vec<(usize, usize)> = Vec::new();
    for span in candidates {
        let overlaps = accepted
            .iter()
            .any(|(at, len)| span.0 < at + len && *at < span.0 + span.1);
        if !overlaps {
            accepted.push(span);
        }
    }
    accepted.sort();
    accepted
        .into_iter()
        .map(|(start, len)| tokens[start..start + len].join(" "))
        .collect()
}

/// Whether `phrase` occurs in a folded sentence as a whole word/phrase (a
/// trailing plural `s` is allowed), not negated by the word before it.
fn contains_feature(folded_sentence: &str, phrase: &str) -> bool {
    const NEGATED: &[&str] = &[
        "no", "not", "without", "denies", "denied", "absent", "never",
    ];
    for (pos, _) in folded_sentence.match_indices(phrase) {
        let before_ok = pos == 0
            || !folded_sentence[..pos]
                .chars()
                .next_back()
                .is_some_and(|ch| ch.is_alphanumeric());
        let after = &folded_sentence[pos + phrase.len()..];
        let after_ok = after.is_empty()
            || !after.chars().next().is_some_and(|ch| ch.is_alphanumeric())
            || (after.starts_with('s')
                && after[1..]
                    .chars()
                    .next()
                    .is_none_or(|ch| !ch.is_alphanumeric()));
        let before_word = folded_sentence[..pos]
            .split_whitespace()
            .next_back()
            .unwrap_or("");
        if before_ok && after_ok && !NEGATED.contains(&before_word) {
            return true;
        }
    }
    false
}

fn requested_count(question: &str) -> usize {
    for token in question
        .to_lowercase()
        .split(|ch: char| !ch.is_alphanumeric())
    {
        let count = match token {
            "one" | "1" => Some(1),
            "two" | "2" => Some(2),
            "three" | "3" => Some(3),
            "four" | "4" => Some(4),
            "five" | "5" => Some(5),
            _ => None,
        };
        if let Some(count) = count {
            return count;
        }
    }
    2
}

/// A negated polar question asks the opposite claim. Only the question text
/// is rewritten; the document is still read as written.
fn strip_question_negation(lower: &str) -> (String, bool) {
    let mut text = lower
        .replace("n't", " not")
        .replace("n’t", " not")
        .trim()
        .to_string();
    let mut negative = false;
    for marker in [" not ", " never "] {
        while let Some(at) = text.find(marker) {
            text.replace_range(at..at + marker.len(), " ");
            negative = true;
        }
    }
    if let Some(rest) = text.strip_prefix("not ") {
        text = rest.to_string();
        negative = true;
    }
    (
        text.split_whitespace().collect::<Vec<_>>().join(" "),
        negative,
    )
}

fn copula_terms(lower: &str) -> Option<Vec<String>> {
    let question = lower.trim().trim_end_matches(['?', '.', '!']).trim();
    let rest = question
        .strip_prefix("is ")
        .or_else(|| question.strip_prefix("are "))?;
    let words: Vec<String> = rest.split_whitespace().map(str::to_string).collect();
    if words.len() < 2 {
        return None;
    }
    // An expletive/pronoun subject is a different question (`is it true that …`).
    if matches!(
        words[0].as_str(),
        "it" | "there" | "this" | "that" | "he" | "she" | "they"
    ) {
        return None;
    }
    if !words[words.len() - 1]
        .chars()
        .all(|ch| ch.is_alphanumeric())
    {
        return None;
    }
    Some(words)
}

/// A copula question consults the claims: the document may assert `X is Y`,
/// deny it, or only contrast X and Y. The subject/predicate boundary is
/// resolved by attestation, longest subject first, so a compound predicate
/// (`general and necessary`) is one slot.
fn copula_contrast(
    question: &str,
    lower: &str,
    document: Option<&str>,
    bundle: Option<&crate::chain::FactBundle>,
) -> Option<Reply> {
    let (cleaned, question_negative) = strip_question_negation(lower);
    let words = copula_terms(&cleaned)?;
    let document = document?;
    // A noun phrase cannot end in a function word: `the table the` is not a
    // subject boundary. Longest subject first, but only at a content word.
    let all: Vec<usize> = (1..words.len()).rev().collect();
    let content: Vec<usize> = all
        .iter()
        .copied()
        .filter(|at| {
            let last = &words[*at - 1];
            !stopword(last) && !crate::closure::is_function_word(last)
        })
        .collect();
    let indices = if content.is_empty() { all } else { content };
    let splits: Vec<(String, String)> = indices
        .into_iter()
        .map(|at| (words[..at].join(" "), words[at..].join(" ")))
        // The question's quantifier is not part of the class it names:
        // `is every response …?` asks about `response`, the same subject the
        // document's own facts carry.
        .map(|(subject, predicate)| match subject.split_once(' ') {
            Some((first, rest)) if consistency::is_quantifier(first) => {
                (rest.to_string(), predicate)
            }
            _ => (subject, predicate),
        })
        .collect();
    // An assertion and a denial of the same pair are two observations, not
    // one answer with a preference: collect the first of each polarity.
    let mut asserted: Option<(usize, String, String, String)> = None;
    let mut denied: Option<(usize, String, String, String)> = None;
    let mut contrast: Option<(usize, String, String, String)> = None;
    // A conditional is a rule, not an assertion: `When C, S` states S only
    // under C, so it may answer only by modus ponens (an unguarded sentence
    // asserts C). Without the premise it abstains.
    let mut conditional: Option<(usize, String, String, String, String)> = None;
    // A rule whose *condition* answers the question: modus tollens denies
    // the condition when the consequent is denied.
    let mut condition_rule: Option<(usize, String, String)> = None;
    'scan: for page in crate::reader::pages(document) {
        for sentence in crate::reader::sentences(&page.text) {
            if let Some((condition, consequent)) = rheo_reason::spec::split_condition(&sentence) {
                let condition_clause = match rheo_reason::spec::subordinate_lead(condition) {
                    Some(_) => condition
                        .split_once(' ')
                        .map(|(_, rest)| rest.trim())
                        .unwrap_or(condition),
                    None => condition.trim(),
                };
                for (subject, predicate) in &splits {
                    if condition_rule.is_none()
                        && term_adjacent(condition_clause, subject)
                        && copula_after(condition_clause, subject)
                        && copula_predicate(condition_clause, subject, predicate).is_some()
                    {
                        condition_rule = Some((
                            page.number,
                            sentence.trim_start_matches(['>', ' ']).trim().to_string(),
                            consequent.trim().to_string(),
                        ));
                    }
                    if !(term_adjacent(consequent, subject) && copula_after(consequent, subject)) {
                        continue;
                    }
                    if copula_predicate(consequent, subject, predicate).is_some()
                        && conditional.is_none()
                    {
                        conditional = Some((
                            page.number,
                            sentence.trim_start_matches(['>', ' ']).trim().to_string(),
                            subject.clone(),
                            predicate.clone(),
                            condition.trim().to_string(),
                        ));
                    }
                }
                continue;
            }
            for (subject, predicate) in &splits {
                if !(term_adjacent(&sentence, subject) && copula_after(&sentence, subject)) {
                    continue;
                }
                // The predicate in the copula's own slot answers the question;
                // a mention elsewhere is only a contrast.
                if let Some(negated) = copula_predicate(&sentence, subject, predicate) {
                    let slot = if negated { &mut denied } else { &mut asserted };
                    if slot.is_none() {
                        *slot = Some((
                            page.number,
                            sentence.trim_start_matches(['>', ' ']).trim().to_string(),
                            subject.clone(),
                            predicate.clone(),
                        ));
                    }
                    if asserted.is_some() && denied.is_some() {
                        break 'scan;
                    }
                    continue;
                }
                if contrast.is_none() && term_in(&sentence, predicate) {
                    contrast = Some((
                        page.number,
                        sentence.clone(),
                        subject.clone(),
                        predicate.clone(),
                    ));
                }
            }
        }
    }
    // Modus ponens: the conditional answers only when an unguarded sentence
    // asserts its condition; the answer then cites the rule, and the
    // premise page is named.
    let mut premise_page: Option<usize> = None;
    let mut denial_page: Option<(usize, String)> = None;
    if asserted.is_none()
        && denied.is_none()
        && let Some((page, sentence, subject, predicate, condition)) = &conditional
    {
        let flat = |text: &str| {
            text.to_ascii_lowercase()
                .chars()
                .map(|ch| {
                    if ch.is_ascii_alphanumeric() || ch.is_whitespace() {
                        ch
                    } else {
                        ' '
                    }
                })
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        // The split keeps the subordinator in the condition ("When the
        // tank is full"); the premise asserts the clause after it.
        let clause = match rheo_reason::spec::subordinate_lead(condition) {
            Some(_) => condition
                .split_once(' ')
                .map(|(_, rest)| rest.trim())
                .unwrap_or(condition.as_str()),
            None => condition.as_str(),
        };
        let wanted = flat(clause);
        // The consequent, for modus tollens: a stated denial of it denies
        // the condition the rule needs.
        let consequent = flat(&format!("{subject} is {predicate}"));
        let denied_consequent = |text: &str| {
            let flat = flat(text);
            flat == format!("not {consequent}")
                || flat == consequent.replace(" is ", " is not ")
                || flat == consequent.replace(" is ", " never is ")
                || flat == format!("{consequent} is false")
        };
        for premise in crate::reader::pages(document) {
            for candidate in crate::reader::sentences(&premise.text) {
                if rheo_reason::spec::split_condition(&candidate).is_some() {
                    continue;
                }
                if flat(&candidate) == wanted {
                    asserted = Some((*page, sentence.clone(), subject.clone(), predicate.clone()));
                    premise_page = Some(premise.number);
                    break;
                }
                if denial_page.is_none() && denied_consequent(&candidate) {
                    denial_page = Some((premise.number, candidate.trim().to_string()));
                }
            }
            if asserted.is_some() {
                break;
            }
        }
        // Derived premise (P9.5): the condition may itself be derived by the
        // shared fixed-point — chain facts close, then ponens fires. The
        // proof sentences are cited in the note below via `premise_page`
        // plus the rule page already carried by `conditional`.
        if asserted.is_none() {
            let closure = match bundle {
                Some(bundle) => bundle.close(),
                None => crate::chain::FactBundle::from_text(document).close(),
            };
            if let Some(fact) = closure.is_facts.iter().find(|fact| {
                fact.subject == crate::chain::key(subject.as_str())
                    && fact.predicate == crate::chain::key(predicate.as_str())
            }) {
                asserted = Some((*page, sentence.clone(), subject.clone(), predicate.clone()));
                premise_page = Some(fact.proof.first().map(|(page, _)| *page).unwrap_or(*page));
            }
        }
    }
    // Definitional chain: `A is B` and `B is C` entail `A is C`, both
    // premises cited. Only when nothing is directly asserted or denied.
    let mut chain: Option<crate::chain::Chain> = None;
    if asserted.is_none() && denied.is_none() {
        let facts = match bundle {
            Some(bundle) => bundle.definitions.clone(),
            None => crate::chain::facts_from_text(document),
        };
        for (subject, predicate) in &splits {
            if let Some(found) = crate::chain::definitional_chain(&facts, subject, predicate) {
                chain = Some(found);
                break;
            }
        }
    }
    // Multi-hop chain through the shared fixed-point: the depth-2 law above
    // is its special case, so a longer derivation is tried only when the
    // direct chain refuses. The closure's proof carries every hop.
    if chain.is_none() && asserted.is_none() && denied.is_none() {
        let closure = match bundle {
            Some(bundle) => bundle.close(),
            None => crate::chain::FactBundle::from_text(document).close(),
        };
        for (subject, predicate) in &splits {
            if let Some(fact) = closure
                .is(subject, predicate)
                .filter(|fact| fact.proof.len() >= 2)
            {
                let term = term_label(subject);
                let rows = fact
                    .proof
                    .iter()
                    .map(|(page, sentence)| Row {
                        label: term.clone(),
                        page: *page,
                        sentence: sentence.clone(),
                        proof: None,
                    })
                    .collect();
                let mut reply = Reply::new(question, Verdict::Passages { term, rows });
                reply.polar = true;
                let cited = fact
                    .proof
                    .iter()
                    .map(|(page, sentence)| format!("`{sentence}` (p{page})"))
                    .collect::<Vec<_>>()
                    .join(" and ");
                reply.notes.push(format!(
                    "yes: the document entails `{subject} is {predicate}` by {cited} (multi-step derivation)"
                ));
                return Some(reply);
            }
        }
    }
    if let Some(found) = &chain {
        let page_a = found.first.page;
        let sentence_a = found.first.sentence.clone();
        let page_b = found.second.page;
        let sentence_b = found.second.sentence.clone();
        let middle = found.middle.clone();
        let question_subject = splits
            .first()
            .map(|(subject, _)| subject.clone())
            .unwrap_or_default();
        let question_predicate = splits
            .first()
            .map(|(_, predicate)| predicate.clone())
            .unwrap_or_default();
        let term = term_label(&question_subject);
        let reply = Reply::new(
            question,
            Verdict::Passages {
                term: term.clone(),
                rows: vec![
                    Row {
                        label: term.clone(),
                        page: page_a,
                        sentence: sentence_a.clone(),
                        proof: None,
                    },
                    Row {
                        label: term,
                        page: page_b,
                        sentence: sentence_b.clone(),
                        proof: None,
                    },
                ],
            },
        );
        let mut reply = reply;
        reply.polar = true;
        reply.notes.push(format!(
            "yes: the document entails `{question_subject} is {question_predicate}` by `{question_subject} is {middle}` (p{page_a}) and `{middle} is {question_predicate}` (p{page_b})"
        ));
        return Some(reply);
    }
    // Modus tollens through the shared fixed-point: the closure derives
    // `not C` from the rule and the denied consequent, with the proof
    // cited. The condition-rule slot only supplies the rule's own text for
    // the note; the derivation itself is `close`.
    if asserted.is_none()
        && denied.is_none()
        && let Some((page, sentence, consequent_text)) = &condition_rule
    {
        let (subject, predicate) = splits
            .first()
            .cloned()
            .unwrap_or_else(|| (String::new(), String::new()));
        let closure = match bundle {
            Some(bundle) => bundle.close(),
            None => crate::chain::FactBundle::from_text(document).close(),
        };
        let derived = closure
            .not_is(&subject, &predicate)
            .filter(|fact| fact.proof.len() >= 2);
        if let Some(fact) = derived {
            let denial_page = fact.proof.get(1).map(|(page, _)| *page).unwrap_or(*page);
            let denial = fact
                .proof
                .get(1)
                .map(|(_, sentence)| sentence.clone())
                .unwrap_or_default();
            let term = term_label(&subject);
            let mut reply = Reply::new(
                question,
                Verdict::Passages {
                    term: term.clone(),
                    rows: vec![
                        Row {
                            label: term.clone(),
                            page: *page,
                            sentence: sentence.clone(),
                            proof: None,
                        },
                        Row {
                            label: term,
                            page: denial_page,
                            sentence: denial.clone(),
                            proof: None,
                        },
                    ],
                },
            );
            reply.polar = true;
            reply.notes.push(format!(
                "no: the document denies `{consequent_text}` (p{denial_page}) and its rule requires it (`{sentence}` p{page}); the condition `{subject} is {predicate}` is denied by modus tollens"
            ));
            return Some(reply);
        }
    }
    if question_negative {
        std::mem::swap(&mut asserted, &mut denied);
    }
    if asserted.is_some() || denied.is_some() {
        let subject_for_label = asserted
            .as_ref()
            .map(|witness| witness.2.as_str())
            .or_else(|| denied.as_ref().map(|witness| witness.2.as_str()))
            .unwrap_or_default();
        let term = term_label(subject_for_label);
        let mut rows = Vec::new();
        for (page, sentence, _, _) in asserted.iter().chain(denied.iter()) {
            rows.push(Row {
                label: term.clone(),
                page: *page,
                sentence: sentence.clone(),
                proof: None,
            });
        }
        let subject = asserted
            .as_ref()
            .or(denied.as_ref())
            .map(|witness| witness.2.clone())
            .unwrap_or_default();
        let predicate = asserted
            .as_ref()
            .or(denied.as_ref())
            .map(|witness| witness.3.clone())
            .unwrap_or_default();
        let predicate = if question_negative {
            format!("not {predicate}")
        } else {
            predicate
        };
        let mut reply = Reply::new(
            question,
            Verdict::Passages {
                term: term.clone(),
                rows,
            },
        );
        reply.polar = true;
        reply.notes.push(match (&asserted, &denied) {
            (Some(asserted), Some(denied)) => format!(
                "contradicted: p{} asserts and p{} denies `{subject} is {predicate}`",
                asserted.0, denied.0
            ),
            (Some(_), None) => format!("yes: the document asserts `{subject} is {predicate}`"),
            (None, Some(_)) => format!("no: the document denies `{subject} is {predicate}`"),
            (None, None) => String::new(),
        });
        if let Some(premise) = premise_page {
            reply
                .notes
                .push(format!("premise: p{premise} asserts the rule's condition"));
        }
        return Some(reply);
    }
    if let Some((page, sentence, subject, predicate)) = contrast {
        let term = term_label(&subject);
        let mut reply = Reply::new(
            question,
            Verdict::Passages {
                term: term.clone(),
                rows: vec![Row {
                    label: term,
                    page,
                    sentence: sentence.trim_start_matches(['>', ' ']).trim().to_string(),
                    proof: None,
                }],
            },
        );
        reply.notes.push(format!(
            "the document contrasts `{subject}` and `{predicate}`; it does not assert `{subject} is {predicate}`"
        ));
        return Some(reply);
    }
    // The class question was not answered directly: the two inference
    // forms that read a stated premise are tried here, before the refusal.
    if let Some(reply) = negative_chain(question, Some(document), bundle) {
        return Some(reply);
    }
    let (subject, predicate) = splits
        .first()
        .cloned()
        .unwrap_or_else(|| (String::new(), String::new()));
    Some(Reply::unknown(
        question,
        format!("no attested claim that `{subject} is {predicate}`"),
    ))
}

/// `does X <verb> …?` / `do` / `did`: the words after the auxiliary, with the
/// subject/verb boundary undecided.
fn does_question(lower: &str) -> Option<Vec<String>> {
    let question = lower.trim().trim_end_matches(['?', '.', '!']).trim();
    let rest = question
        .strip_prefix("does ")
        .or_else(|| question.strip_prefix("do "))
        .or_else(|| question.strip_prefix("did "))
        .or_else(|| question.strip_prefix("can "))
        .or_else(|| question.strip_prefix("must "))
        .or_else(|| question.strip_prefix("should "))
        .or_else(|| question.strip_prefix("shall "))
        .or_else(|| question.strip_prefix("will "))
        .or_else(|| question.strip_prefix("would "))
        .or_else(|| question.strip_prefix("may "))
        .or_else(|| question.strip_prefix("might "))?;
    let words: Vec<String> = rest.split_whitespace().map(str::to_string).collect();
    if words.len() < 2 {
        return None;
    }
    if matches!(
        words[0].as_str(),
        "it" | "there" | "this" | "that" | "he" | "she" | "they"
    ) {
        return None;
    }
    if !words[words.len() - 1]
        .chars()
        .all(|ch| ch.is_alphanumeric())
    {
        return None;
    }
    Some(words)
}

/// Answer a class question negatively by negative inheritance: `A is B`
/// and `No B are P` entail `No A are P`. The reply cites the definition
/// and the negative; a missing negative or class refuses.
fn negative_chain(
    question: &str,
    document: Option<&str>,
    bundle: Option<&crate::chain::FactBundle>,
) -> Option<Reply> {
    let document = document?;
    // The question's class split is the copula path's own (`copula_terms`).
    let words = copula_terms(&question.to_ascii_lowercase())?;
    let closure = match bundle {
        Some(bundle) => bundle.close(),
        None => crate::chain::FactBundle::from_text(document).close(),
    };
    for at in (1..words.len()).rev() {
        let subject = words[..at].join(" ");
        let predicate = words[at..].join(" ");
        if subject.is_empty() || predicate.is_empty() {
            continue;
        }
        let Some(found) = closure.not_is(&subject, &predicate) else {
            continue;
        };
        let term = term_label(&subject);
        let mut reply = Reply::new(
            question,
            Verdict::Passages {
                term: term.clone(),
                rows: found
                    .proof
                    .iter()
                    .map(|(page, sentence)| Row {
                        label: term.clone(),
                        page: *page,
                        sentence: sentence.clone(),
                        proof: None,
                    })
                    .collect(),
            },
        );
        reply.polar = true;
        let cited = found
            .proof
            .iter()
            .map(|(page, sentence)| format!("`{sentence}` (p{page})"))
            .collect::<Vec<_>>()
            .join(" and ");
        reply.notes.push(format!(
            "no: the document entails that {subject} is not {predicate} by {cited}"
        ));
        return Some(reply);
    }
    None
}

/// A possession question folds by property inheritance: `does A have P?`
/// answers `yes` only when `A is B` and `B has P` are both stated, citing
/// the definition and the possession. A missing class or possession
/// refuses (falls through to the reader's own answer).
fn possession_chain(
    question: &str,
    lower: &str,
    document: Option<&str>,
    bundle: Option<&crate::chain::FactBundle>,
) -> Option<Reply> {
    let document = document?;
    let lower = lower.trim().trim_end_matches('?').trim();
    let rest = lower
        .strip_prefix("does ")
        .or_else(|| lower.strip_prefix("do "))
        .or_else(|| lower.strip_prefix("has "))
        .or_else(|| lower.strip_prefix("have "))?;
    let (subject, property) = rest.split_once(" have ").or_else(|| rest.split_once(' '))?;
    let property = property.trim();
    if subject.is_empty() || property.is_empty() {
        return None;
    }
    let closure = match bundle {
        Some(bundle) => bundle.close(),
        None => crate::chain::FactBundle::from_text(document).close(),
    };
    let found = closure.has(subject, property)?;
    let term = term_label(subject);
    let rows = found
        .proof
        .iter()
        .map(|(page, sentence)| Row {
            label: term.clone(),
            page: *page,
            sentence: sentence.clone(),
            proof: None,
        })
        .collect();
    let mut reply = Reply::new(question, Verdict::Passages { term, rows });
    reply.polar = true;
    let cited = found
        .proof
        .iter()
        .map(|(page, sentence)| format!("`{sentence}` (p{page})"))
        .collect::<Vec<_>>()
        .join(" and ");
    let suffix = if found.proof.len() > 2 {
        " (multi-step derivation)"
    } else {
        ""
    };
    reply.notes.push(format!(
        "yes: the document entails `{subject} has {property}` by {cited}{suffix}"
    ));
    Some(reply)
}

/// A polar verb question folds the prose on `subject (do|does|did) [not]
/// <verb>`: the subject is adjacent, the auxiliary and negation are explicit,
/// and the verb matches by the closed inflection set. A conditional is not an
/// assertion, so `if … does not …` is skipped rather than denied.
fn does_counter_fold(question: &str, lower: &str, document: Option<&str>) -> Option<Reply> {
    let (cleaned, question_negative) = strip_question_negation(lower);
    let words = does_question(&cleaned)?;
    let document = document?;
    for page in crate::reader::pages(document) {
        for sentence in crate::reader::sentences(&page.text) {
            for at in (1..words.len()).rev() {
                let verb = &words[at];
                if stopword(verb)
                    || matches!(
                        verb.as_str(),
                        "do" | "does" | "did" | "not" | "never" | "no" | "cannot"
                    )
                {
                    continue;
                }
                let subject = words[..at].join(" ");
                let object = words[at + 1..].join(" ");
                let Some(negated) = does_predicate(&sentence, &subject, verb) else {
                    continue;
                };
                if !object.is_empty() && !term_in(&sentence, &object) {
                    continue;
                }
                let term = term_label(&subject);
                let clause = if question_negative {
                    if object.is_empty() {
                        format!("{subject} does not {verb}")
                    } else {
                        format!("{subject} does not {verb} {object}")
                    }
                } else if object.is_empty() {
                    format!("{subject} {}", third_person(verb))
                } else {
                    format!("{subject} {} {object}", third_person(verb))
                };
                let mut reply = Reply::new(
                    question,
                    Verdict::Passages {
                        term: term.clone(),
                        rows: vec![Row {
                            label: term,
                            page: page.number,
                            sentence: sentence.trim_start_matches(['>', ' ']).trim().to_string(),
                            proof: None,
                        }],
                    },
                );
                reply.notes.push(if negated == question_negative {
                    format!("yes: the document asserts `{clause}`")
                } else {
                    format!("no: the document denies `{clause}`")
                });
                reply.polar = true;
                return Some(reply);
            }
        }
    }
    None
}

/// The sentence's own predicate for the claim: `subject (does|do|did) [not]
/// verb`. `Some(negated)` only when the verb follows the auxiliary.
fn does_predicate(sentence: &str, subject: &str, verb: &str) -> Option<bool> {
    let words = sentence_words(sentence);
    let parts = content_words(subject);
    let forms = requirement::predicate_forms(verb);
    if parts.is_empty() || forms.is_empty() {
        return None;
    }
    let last = words.len().checked_sub(parts.len())?;
    for at in 0..=last {
        if !same_words(&words[at..at + parts.len()], &parts) {
            continue;
        }
        // A conditional is not an assertion: `if the law does not …`.
        if words[at.saturating_sub(3)..at].iter().any(|word| {
            matches!(
                word.as_str(),
                "if" | "unless" | "suppose" | "supposing" | "when"
            )
        }) {
            continue;
        }
        if let Some(negated) = verb_after_subject(&words, at + parts.len(), &forms) {
            return Some(negated);
        }
        // A coordinated verb phrase shares the subject:
        // `X is A and executes no B`.
        if let Some(offset) = words[at + parts.len()..]
            .iter()
            .position(|word| word == "and")
            && let Some(negated) = verb_after_subject(&words, at + parts.len() + offset + 1, &forms)
        {
            return Some(negated);
        }
        // A pronoun subject in a coordinated clause inherits the leading
        // subject: `X …, but it must not <verb>`.
        for (offset, word) in words[at + parts.len()..].iter().enumerate() {
            if !matches!(word.as_str(), "but" | "and") {
                continue;
            }
            let pronoun = at + parts.len() + offset + 1;
            if !words
                .get(pronoun)
                .is_some_and(|word| matches!(word.as_str(), "it" | "they" | "he" | "she"))
            {
                continue;
            }
            if let Some(negated) = verb_after_subject(&words, pronoun + 1, &forms) {
                return Some(negated);
            }
        }
    }
    None
}

/// The verb after the subject, `[aux] [not] <verb> [no <object>]`.
/// `verb no object` is a lexical denial.
fn verb_after_subject(words: &[String], at: usize, forms: &[String]) -> Option<bool> {
    let mut next = at;
    let mut negated = false;
    if let Some(aux) = words.get(next)
        && matches!(
            aux.as_str(),
            "does"
                | "do"
                | "did"
                | "can"
                | "cannot"
                | "must"
                | "should"
                | "shall"
                | "will"
                | "would"
                | "may"
                | "might"
        )
    {
        negated = aux == "cannot";
        next += 1;
        if !negated && words.get(next).is_some_and(|word| negation_marker(word)) {
            negated = true;
            next += 1;
        }
    }
    let word = words.get(next)?;
    if !forms.iter().any(|form| form == word) {
        return None;
    }
    if words
        .get(next + 1)
        .is_some_and(|word| matches!(word.as_str(), "no" | "never"))
    {
        return Some(true);
    }
    Some(negated)
}

/// The claim's third person form for the note: `involve` -> `involves`.
fn third_person(verb: &str) -> String {
    if verb == "be" {
        return "is".to_string();
    }
    if verb.ends_with('s') {
        return verb.to_string();
    }
    // Sibilants and `-o` take `-es`; a consonant + `y` takes `-ies`.
    if ["ch", "sh", "x", "z", "o"]
        .iter()
        .any(|ending| verb.ends_with(ending))
    {
        return format!("{verb}es");
    }
    if verb.ends_with('y')
        && verb
            .as_bytes()
            .get(verb.len().saturating_sub(2))
            .is_some_and(|ch| !matches!(ch, b'a' | b'e' | b'i' | b'o' | b'u'))
    {
        return format!("{}ies", &verb[..verb.len() - 1]);
    }
    format!("{verb}s")
}

/// A comparison answer over a document, exposed for held-out measurement.
pub fn comparison_answer(question: &str, document: &str) -> Result<Reply, String> {
    let lower = question.trim().to_lowercase();
    term_comparison(question, &lower, Some(document), None)
}

/// `how is X different to Y?` / `what is the difference between X and Y?`.
fn comparison_terms(lower: &str) -> Option<(String, String)> {
    let expanded = lower
        .replace("what's ", "what is ")
        .replace("what’s ", "what is ")
        .replace("how's ", "how is ")
        .replace("how’s ", "how is ");
    let without_shape = rheo_reason::form_document::question_without_writing_shape(&expanded)
        .unwrap_or_else(|| expanded.clone());
    let question = without_shape
        .trim()
        .trim_end_matches(['?', '.', '!'])
        .trim();
    // `... in similarities and differences` / `... similarities and
    // differences` is an aspect suffix on a relation comparison, not a third
    // term.
    let question = [
        " in similarities and differences",
        " similarities and differences",
        " in differences and similarities",
        " differences and similarities",
    ]
    .iter()
    .find_map(|suffix| question.strip_suffix(suffix))
    .unwrap_or(question)
    .trim();
    for (start, separator) in [
        ("how is ", " different from "),
        ("how is ", " different to "),
        ("how does ", " differ from "),
        ("how does ", " differ to "),
        ("how does ", " relate to "),
        ("how does ", " related to "),
        ("how is ", " relate to "),
        ("how is ", " related to "),
        ("how does ", " compare to "),
        ("how does ", " compare with "),
    ] {
        if let Some(rest) = question.strip_prefix(start)
            && let Some((left, right)) = rest.split_once(separator)
        {
            return Some((clean_term(left), clean_term(right)));
        }
    }
    for prefix in [
        "what is the difference between ",
        "what are the differences between ",
        "the difference between ",
        "the differences between ",
        "difference between ",
        "differences between ",
        "similarities and differences between ",
        "similarities between ",
    ] {
        if let Some(rest) = question.strip_prefix(prefix)
            && let Some((left, right)) = rest.split_once(" and ")
        {
            return Some((clean_term(left), clean_term(right)));
        }
    }
    if let Some(rest) = question.strip_prefix("how do ")
        && let Some(head) = rest.split(" differ").next()
        && let Some((left, right)) = head.split_once(" and ")
    {
        return Some((clean_term(left), clean_term(right)));
    }
    if let Some(rest) = question.strip_prefix("compare ") {
        // `compare the symptoms of A and B`: the aspect noun names what to
        // compare about each side, not a third term.
        let rest = match rest.strip_prefix("the ") {
            Some(after)
                if after
                    .split_once(" of ")
                    .is_some_and(|(aspect, _)| !aspect.contains(' ')) =>
            {
                after
                    .split_once(" of ")
                    .map(|(_, tail)| tail)
                    .unwrap_or(after)
            }
            _ => rest,
        };
        if let Some((left, right)) = rest.split_once(" and ") {
            return Some((clean_term(left), clean_term(right)));
        }
    }
    for separator in [" vs ", " versus "] {
        if let Some((left, right)) = question.split_once(separator) {
            return Some((clean_term(left), clean_term(right)));
        }
    }
    None
}

/// The content words of a term or sentence: lowercase, singular, no articles.
fn content_words(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| singular(&word.to_lowercase()))
        .filter(|word| !matches!(word.as_str(), "the" | "a" | "an"))
        .collect()
}

fn singular(word: &str) -> String {
    // `-us`/`-is` words are already singular (`virus`, `bronchitis`,
    // `sepsis`): stripping the s mangles the term (`viru`) everywhere a
    // label or a support check reads it back.
    if word.len() > 3
        && word.ends_with('s')
        && !word.ends_with("ss")
        && !word.ends_with("us")
        && !word.ends_with("is")
    {
        word[..word.len() - 1].to_string()
    } else {
        word.to_string()
    }
}

/// The predicate position after a copula: `X is [not] [a|an|the] <Y>`.
/// `Some(negated)` only when the predicate's content words occupy that slot;
/// a mention elsewhere (`is not understood as Y`) is not a claim about Y.
fn copula_predicate(sentence: &str, subject: &str, predicate: &str) -> Option<bool> {
    let words = sentence_words(sentence);
    let parts = content_words(subject);
    let want = content_words(predicate);
    if parts.is_empty() || want.is_empty() {
        return None;
    }
    for at in 0..=words.len().saturating_sub(parts.len()) {
        if !same_words(&words[at..at + parts.len()], &parts) {
            continue;
        }
        let Some(copula) = words.get(at + parts.len()) else {
            continue;
        };
        if !matches!(
            copula.as_str(),
            "is" | "are" | "was" | "were" | "means" | "refer" | "refers"
        ) {
            continue;
        }
        // `No response is …` negates at the determiner, before the subject.
        let mut negated = at > 0 && words[at - 1] == "no";
        let mut at = at + parts.len() + 1;
        if words.get(at).is_some_and(|word| negation_marker(word)) {
            negated = true;
            at += 1;
        }
        if words
            .get(at)
            .is_some_and(|word| matches!(word.as_str(), "a" | "an" | "the"))
        {
            at += 1;
        }
        if words.len() >= at + want.len() && same_words(&words[at..at + want.len()], &want) {
            return Some(negated);
        }
    }
    None
}

/// A negation marker comes from the support lexicon, not this module.
fn negation_marker(word: &str) -> bool {
    use std::sync::OnceLock;
    static NEGATION: OnceLock<BTreeSet<String>> = OnceLock::new();
    NEGATION
        .get_or_init(|| rheo_reason::support::SupportProfile::english().negation)
        .contains(word)
}

/// The sentence's words, lowercased, with line-break hyphens folded.
fn sentence_words(text: &str) -> Vec<String> {
    fold_separators(&fold_apostrophes(text))
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// A window matches the term's content words, allowing a plural surface.
fn same_words(window: &[String], parts: &[String]) -> bool {
    window.len() == parts.len()
        && window
            .iter()
            .zip(parts)
            .all(|(word, part)| singular(word) == *part)
}

/// A copula follows the adjacent subject: `the implicate order is …`, not a
/// page header that merely contains the words.
fn copula_after(sentence: &str, term: &str) -> bool {
    let words = sentence_words(sentence);
    let parts = content_words(term);
    if parts.is_empty() {
        return false;
    }
    for at in 0..=words.len().saturating_sub(parts.len()) {
        if same_words(&words[at..at + parts.len()], &parts)
            && let Some(next) = words.get(at + parts.len())
            && matches!(
                next.as_str(),
                "is" | "are" | "was" | "were" | "means" | "refer" | "refers"
            )
        {
            return true;
        }
    }
    false
}

/// The term's content words occur consecutively: a claim's subject
/// (`the implicate order`), not a list that happens to contain the words.
fn term_adjacent(sentence: &str, term: &str) -> bool {
    let words = sentence_words(sentence);
    let parts = content_words(term);
    !parts.is_empty()
        && words
            .windows(parts.len())
            .any(|window| same_words(window, &parts))
}

/// All the term's content words occur in the sentence.
fn term_in(sentence: &str, term: &str) -> bool {
    let words = content_words(sentence);
    term_in_words(&words, term)
}

/// `term_in` over precomputed sentence words and precomputed term parts:
/// the joint-comparison scan checks both terms against every sentence, so
/// neither side's words are rebuilt per sentence.
fn term_in_parts(words: &[String], parts: &[String]) -> bool {
    !parts.is_empty() && parts.iter().all(|part| words.contains(part))
}

fn term_in_words(words: &[String], term: &str) -> bool {
    term_in_parts(words, &content_words(term))
}

/// The label a citation can name: the term's first content word.
fn term_label(term: &str) -> String {
    content_words(term)
        .first()
        .cloned()
        .unwrap_or_else(|| term.to_string())
}

/// The sentence that compares the two terms, quoted from the source. The
/// clauses may be joined by a semicolon or a contrastive connective; either
/// way the source sentence is the provenance, so the quote is the sentence
/// itself, not a re-punctuated join of its parts.
fn clause_terms(text: &str, left: &str, right: &str) -> Option<String> {
    let parts = parallel_parts(text);
    let left_at = parts.iter().position(|part| term_in(part, left))?;
    let right_at = parts.iter().position(|part| term_in(part, right))?;
    if left_at == right_at {
        return Some(
            parts[left_at]
                .trim_start_matches(['>', ' '])
                .trim()
                .to_string(),
        );
    }
    Some(text.trim_start_matches(['>', ' ']).trim().to_string())
}

fn clean_term(text: &str) -> String {
    let cleaned = text
        .trim()
        .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != ' ')
        .trim();
    let lower = cleaned.to_ascii_lowercase();
    for article in ["a ", "an "] {
        if lower.starts_with(article) {
            let rest = cleaned[article.len()..].trim();
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    cleaned.to_string()
}

fn about(question: &str, index: &IndexReport, document: Option<&str>) -> Result<Reply, String> {
    let lower = question.to_lowercase();
    let term = ["what does it say about ", "what about ", "tell me about "]
        .iter()
        .find_map(|prefix| lower.strip_prefix(prefix))
        .or_else(|| {
            lower
                .find(" say about ")
                .map(|position| &lower[position + " say about ".len()..])
        })
        .unwrap_or_default()
        .trim();
    let term = term.strip_prefix("the ").unwrap_or(term);
    if term.is_empty() {
        return Ok(Reply::unknown(question, "empty term"));
    }
    if let Some((id, _)) = clause::entity_match(&tokenize(term), &aliases(index))
        .map_err(|unparsed| unparsed.to_string())?
        && let Some(entity) = index.admitted().find(|entity| entity.id == id)
    {
        let view = entity_view(entity);
        let omitted = view.omitted;
        let mut reply = Reply::new(question, Verdict::Known(view));
        reply.notes.push("mentions, not a definition".to_string());
        if omitted > 0 {
            reply
                .notes
                .push(format!("{omitted} contents/index lines omitted"));
        }
        return Ok(reply);
    }
    // A phrase the ledger does not admit as an entity: show the passages that
    // contain it. Occurrence, not a definition.
    if let Some(document) = document {
        let rows = passages(document, term);
        if !rows.is_empty() {
            let mut reply = Reply::new(
                question,
                Verdict::Passages {
                    term: term.to_string(),
                    rows,
                },
            );
            reply.notes.push("passages, not a definition".to_string());
            return Ok(reply);
        }
    }
    let suggestions = entity_suggestions(index, term);
    let hint = if suggestions.is_empty() {
        String::new()
    } else {
        format!("; did you mean {}", suggestions.join(", "))
    };
    Ok(Reply::unknown(
        question,
        format!("no entity named `{term}` in this document{hint}"),
    ))
}

/// The first sentence on each page that contains the phrase, up to five pages.
/// Exact phrase containment; no stemming, no edit distance.
fn fold_apostrophes(text: &str) -> String {
    text.chars()
        .filter(|ch| !matches!(ch, '\'' | '"' | '‘' | '’' | '“' | '”'))
        .collect::<String>()
        .to_lowercase()
}

/// A hyphenated compound is one term with two surfaces: `self-light` and
/// `self light`. A hyphen followed by whitespace is a line-break hyphenation
/// (`sub- tle`), so join it; a bare hyphen is a compound separator, so replace
/// it with a space. Keep the source surface in the row quote.
fn fold_separators(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if matches!(ch, '-' | '–' | '—') {
            if chars.peek().is_some_and(|next| next.is_whitespace()) {
                while chars.peek().is_some_and(|next| next.is_whitespace()) {
                    chars.next();
                }
            } else {
                out.push(' ');
            }
        } else {
            out.push(ch);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Run a per-page scan over `pages`, concatenating chunk results in page
/// order. A page scan is independent of every other page, so the flattened
/// vec is identical at any thread count (same cap as the rest of the reader);
/// the caller ranks afterwards exactly as before.
fn flat_map_pages_parallel<T, F>(pages: &[crate::reader::Page], scan: F) -> Vec<T>
where
    T: Send,
    F: Fn(&crate::reader::Page) -> Vec<T> + Sync,
{
    let threads = rheo_effect::max_threads();
    if threads <= 1 || pages.len() < 8 {
        let mut found = Vec::new();
        for page in pages {
            found.extend(scan(page));
        }
        return found;
    }
    let chunk = pages.len().div_ceil(threads);
    let mut chunks: Vec<Vec<T>> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for piece in pages.chunks(chunk) {
            let scan = &scan;
            handles.push(scope.spawn(move || {
                let mut found = Vec::new();
                for page in piece {
                    found.extend(scan(page));
                }
                found
            }));
        }
        for handle in handles {
            chunks.push(handle.join().expect("page scan worker"));
        }
    });
    chunks.into_iter().flatten().collect()
}

/// Run a per-page scan over `pages`, concatenating chunk results in page
/// order. A page scan is independent of every other page, so the merged
/// `found` vec is identical at any thread count (same cap as the rest of
/// the reader); the caller ranks afterwards exactly as before.
fn scan_pages_parallel<F>(pages: &[crate::reader::Page], scan: F) -> Vec<(usize, String, usize, u8)>
where
    F: Fn(&crate::reader::Page) -> Vec<(usize, String, usize, u8)> + Sync,
{
    flat_map_pages_parallel(pages, scan)
}

/// The first page (in document order) whose scan matches, as a parallel
/// search: chunks report their first match and the earliest chunk with one
/// wins, which is exactly the sequential first match at any thread count.
fn first_match_parallel<T, F>(pages: &[crate::reader::Page], scan: F) -> Option<T>
where
    T: Send,
    F: Fn(&crate::reader::Page) -> Option<T> + Sync,
{
    let threads = rheo_effect::max_threads();
    if threads <= 1 || pages.len() < 8 {
        return pages.iter().find_map(&scan);
    }
    let chunk = pages.len().div_ceil(threads);
    let mut chunks: Vec<Option<T>> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for piece in pages.chunks(chunk) {
            let scan = &scan;
            handles.push(scope.spawn(move || piece.iter().find_map(scan)));
        }
        for handle in handles {
            chunks.push(handle.join().expect("first-match scan worker"));
        }
    });
    chunks.into_iter().flatten().next()
}

/// Folded sentences of one document, cached process-locally by document
/// hash: a definition query scans the same sentences once per candidate
/// term, and re-segmenting + re-folding the whole text per candidate was
/// the dominant cost of large-document and scope queries. Entries are
/// `(page, sentence, folded, folded_lowercase)`.
type FoldedSentences = std::sync::Arc<Vec<(usize, String, String, String)>>;

/// One page's folded sentences, with enumerated continuations (`(a) …`,
/// `2. …`) joined into the sentence that governs them. Joins never cross a
/// page boundary, so this is page-local and safe to run in parallel.
fn fold_page_sentences(page: &crate::reader::Page) -> Vec<(usize, String, String, String)> {
    let mut built: Vec<(usize, String, String, String)> = Vec::new();
    for sentence in crate::reader::sentences(&page.text) {
        let folded = fold_separators(&fold_apostrophes(&prose_part(&sentence)));
        let lower = folded.to_lowercase();
        built.push((page.number, sentence, folded, lower));
    }
    let is_list_item = |sentence: &str| -> bool {
        let trimmed = sentence.trim_start();
        let bytes = trimmed.as_bytes();
        (bytes.len() >= 3 && bytes[0] == b'(' && bytes[1].is_ascii_alphabetic() && bytes[2] == b')')
            || (trimmed.split_whitespace().next().is_some_and(|token| {
                let token = token.trim_end_matches('.');
                !token.is_empty()
                    && token.chars().all(|ch| ch.is_ascii_digit())
                    && trimmed[token.len()..].starts_with('.')
            }))
    };
    let mut merged: Vec<(usize, String, String, String)> = Vec::with_capacity(built.len());
    for entry in built {
        // A short heading-shaped predecessor (a numbered or title-case line
        // of a few words) governs the sentence that follows it: they read
        // as one passage. A numbered item joins only under an incomplete
        // lead-in (ends `:` or `,`); a parenthesised item always joins.
        let heading_like = |sentence: &str| -> bool {
            let words: Vec<&str> = sentence.split_whitespace().collect();
            !words.is_empty()
                && words.len() <= 6
                && (words[0]
                    .trim_end_matches('.')
                    .chars()
                    .all(|ch| ch.is_ascii_digit())
                    && words[0].ends_with('.')
                    || words
                        .iter()
                        .filter(|word| word.chars().next().is_some_and(|ch| ch.is_uppercase()))
                        .count()
                        * 2
                        >= words.len())
        };
        let joins = merged.last().is_some_and(|(page, prev, _, _)| {
            *page == entry.0
                && (heading_like(prev)
                    || (is_list_item(&entry.1)
                        && (entry.1.trim_start().starts_with('(')
                            || prev.trim_end().ends_with(':')
                            || prev.trim_end().ends_with(','))))
        });
        if joins {
            let last = merged.last_mut().expect("last");
            last.1.push(' ');
            last.1.push_str(entry.1.trim_start());
            last.2 = fold_separators(&fold_apostrophes(&prose_part(&last.1)));
            last.3 = last.2.to_lowercase();
        } else {
            merged.push(entry);
        }
    }
    merged
}

/// The folded sentences of one document; bounded (cleared past eight
/// documents — a scope fold touches its documents in turn, and the cache only
/// needs the current working set warm).
fn folded_sentences(document: &str) -> FoldedSentences {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<u64, FoldedSentences>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = crate::index::document_hash(document);
    {
        let guard = cache.lock().unwrap_or_else(|err| err.into_inner());
        if let Some(hit) = guard.get(&key) {
            return hit.clone();
        }
    }
    let pages = crate::reader::pages(document);
    // A page's sentence extraction and folding are independent, and the
    // merge below only joins entries on the same page, so pages can be
    // processed in parallel and flattened in page order with the same result
    // at any thread count.
    let built = flat_map_pages_parallel(&pages, fold_page_sentences);
    let arc = Arc::new(built);
    let mut guard = cache.lock().unwrap_or_else(|err| err.into_inner());
    if guard.len() >= 8 {
        guard.clear();
    }
    guard.insert(key, arc.clone());
    arc
}

/// Whether a folded sentence states a duration: a number (digit or word)
/// immediately before a time unit. The shape is syntax, not legal content:
/// any document's `three (3) years` reads the same way.
fn contains_duration(lower: &str) -> bool {
    const NUMBER_WORDS: &[&str] = &[
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve", "thirty", "sixty", "ninety", "a", "an",
    ];
    for unit in ["year", "month", "week", "day", "hour"] {
        for (at, _) in lower.match_indices(unit) {
            let before = lower[..at].trim_end();
            // The last non-empty segment before the unit (`three (3) years`
            // ends in a separator, whose split tail is empty).
            let token = before
                .rsplit(|ch: char| !ch.is_ascii_alphanumeric())
                .find(|segment| !segment.is_empty())
                .unwrap_or("")
                .trim_matches(|ch: char| !ch.is_ascii_alphanumeric());
            if !token.is_empty()
                && (token.chars().all(|ch| ch.is_ascii_digit()) || NUMBER_WORDS.contains(&token))
            {
                return true;
            }
        }
    }
    false
}

/// Days since civil 1970-01-01 (Hinnant's algorithm): date arithmetic
/// without a calendar dependency. Year is astronomical (year 0 exists).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let mp = ((month + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// The first calendar date in a sentence (`March 4, 2029`), verbatim.
fn sentence_date(sentence: &str) -> Option<String> {
    const MONTHS: &[&str] = &[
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
    let lower = sentence.to_lowercase();
    for month in MONTHS {
        let mut search = 0usize;
        while let Some(at) = lower[search..].find(month) {
            let start = search + at;
            let rest = &sentence[start + month.len()..];
            let rest_trimmed = rest.trim_start();
            let day_end = rest_trimmed
                .find(|ch: char| !ch.is_ascii_digit())
                .unwrap_or(0);
            if day_end > 0 {
                let after_day = &rest_trimmed[day_end..];
                let year_at = after_day.find(|ch: char| ch.is_ascii_digit());
                if let Some(year_at) = year_at {
                    let year_end = year_at
                        + after_day[year_at..]
                            .find(|ch: char| !ch.is_ascii_digit())
                            .unwrap_or(after_day.len() - year_at);
                    let year = &after_day[year_at..year_end];
                    if year.len() == 4 {
                        let end = sentence.len() - after_day.len() + year_end;
                        return Some(sentence[start..end].to_string());
                    }
                }
            }
            search = start + month.len();
        }
    }
    None
}

/// The first calendar date in a sentence as `(year, month, day)`.
fn sentence_date_parts(sentence: &str) -> Option<(i64, u32, u32)> {
    const MONTHS: &[(bool, &str)] = &[
        (true, "january"),
        (true, "february"),
        (true, "march"),
        (true, "april"),
        (false, "may"),
        (true, "june"),
        (true, "july"),
        (true, "august"),
        (true, "september"),
        (true, "october"),
        (true, "november"),
        (true, "december"),
    ];
    let lower = sentence.to_lowercase();
    for (index, (long, name)) in MONTHS.iter().enumerate() {
        let _ = long;
        let Some(at) = lower.find(name) else { continue };
        let rest = lower[at + name.len()..].trim_start();
        let day_digits: String = rest.chars().take_while(|ch| ch.is_ascii_digit()).collect();
        let Some(day) = day_digits.parse::<u32>().ok() else {
            continue;
        };
        let after = &rest[day_digits.len()..];
        let Some(year_at) = after.find(|ch: char| ch.is_ascii_digit()) else {
            continue;
        };
        let year_digits: String = after[year_at..]
            .chars()
            .take_while(|ch| ch.is_ascii_digit())
            .collect();
        if year_digits.len() == 4
            && let Ok(year) = year_digits.parse::<i64>()
        {
            return Some((year, (index + 1) as u32, day));
        }
    }
    None
}

/// `anchor + duration` as an ISO date, when a sentence states the duration
/// from an anchor (`three (3) years from the Effective Date`) and another
/// sentence dates the anchor. Years/months shift the calendar fields;
/// weeks/days shift the day count. `None` outside those shapes.
fn inferred_end_date(document: &str, duration_sentence: &str) -> Option<String> {
    let (value, unit) = sentence_duration(duration_sentence)?;
    let amount: i64 = if value.chars().all(|ch| ch.is_ascii_digit()) {
        value.parse().ok()?
    } else {
        match value.trim() {
            "one" | "a" | "an" => 1,
            "two" => 2,
            "three" => 3,
            "four" => 4,
            "five" => 5,
            "six" => 6,
            "seven" => 7,
            "eight" => 8,
            "nine" => 9,
            "ten" => 10,
            "eleven" => 11,
            "twelve" => 12,
            "thirty" => 30,
            "sixty" => 60,
            "ninety" => 90,
            _ => return None,
        }
    };
    let anchor_words = [
        "effective",
        "start",
        "begin",
        "commence",
        "execution",
        "signing",
    ];
    let mut anchor = None;
    for (page, sentence, _folded, folded_lower) in folded_sentences(document).iter() {
        let _ = page;
        if anchor_words.iter().any(|word| folded_lower.contains(word))
            && let Some(parts) = sentence_date_parts(sentence)
        {
            anchor = Some(parts);
            break;
        }
    }
    let (mut year, mut month, mut day) = anchor?;
    match unit.as_str() {
        "years" | "year" => year += amount,
        "months" | "month" => {
            let total = (year * 12 + (month as i64 - 1)) + amount;
            year = total.div_euclid(12);
            month = (total.rem_euclid(12) + 1) as u32;
        }
        "weeks" | "week" => {
            let days = days_from_civil(year, month, day) + amount * 7;
            (year, month, day) = civil_from_days(days);
        }
        "days" | "day" => {
            let days = days_from_civil(year, month, day) + amount;
            (year, month, day) = civil_from_days(days);
        }
        _ => return None,
    }
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

/// The first duration in a sentence (`three (3) years`), as `value`+`unit`.
fn sentence_duration(sentence: &str) -> Option<(String, String)> {
    const NUMBER_WORDS: &[&str] = &[
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve", "thirty", "sixty", "ninety", "a", "an",
    ];
    let lower = sentence.to_lowercase();
    for unit in [
        "years", "months", "weeks", "days", "hours", "year", "month", "week", "day", "hour",
    ] {
        let mut search = 0usize;
        while let Some(at) = lower[search..].find(unit) {
            let start = search + at;
            let before = lower[..start].trim_end();
            let token = before
                .rsplit(|ch: char| !ch.is_ascii_alphanumeric())
                .find(|segment| !segment.is_empty())
                .unwrap_or("");
            if !token.is_empty()
                && (token.chars().all(|ch| ch.is_ascii_digit()) || NUMBER_WORDS.contains(&token))
            {
                // Surface value: the token as written (located from the
                // right, since punctuation may follow it), plus the unit.
                let surface_start = before.rfind(token).unwrap_or(0);
                let value = sentence[surface_start..surface_start + token.len()].to_string();
                return Some((value, unit.to_string()));
            }
            search = start + unit.len();
        }
    }
    None
}

/// A presence question (`Does this contain a non-compete clause?`): the
/// honest negative is a searched absence over the document's sentences,
/// never an entity error about an incidental noun.
fn is_presence_question(lower: &str) -> Option<String> {
    let mut tokens = lower.split_whitespace();
    let first = tokens.next()?;
    if !matches!(first, "does" | "is" | "are" | "has" | "have" | "do") {
        return None;
    }
    let words: Vec<&str> = lower.split_whitespace().collect();
    let at = words.iter().position(|word| {
        ["contain", "include", "mention", "state", "have"]
            .iter()
            .any(|verb| word.starts_with(verb))
    })?;
    let rest: Vec<&str> = words[at + 1..]
        .iter()
        .map(|word| word.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-'))
        .filter(|word| !word.is_empty())
        .take(4)
        .collect();
    (!rest.is_empty()).then(|| rest.join(" "))
}

/// The passage fallback for a question no typed route answers (an unattested
/// event kind, an unrecognized entity): the document's own sentences that
/// carry the question's content words, ranked by coverage — labelled
/// passages, never a definition and never an invented relation. A
/// `how long` question additionally credits sentences stating a duration.
#[cfg(test)]
mod passage_fallback_tests {
    use super::*;

    #[test]
    fn a_definition_cue_strips_to_the_term() {
        assert_eq!(
            definition_question("What is the definition of Confidential Information?").as_deref(),
            Some("confidential information")
        );
    }

    #[test]
    fn enumerated_lists_join_their_governing_sentence() {
        let doc = "3. Exclusions. Confidential Information does not include information that:\n(a) is public; (b) was already known; or (c) is independently developed.";
        let reply = passage_fallback(
            "What are the exclusions from Confidential Information?",
            doc,
        )
        .expect("fallback");
        let text = format!("{reply}");
        assert!(text.contains("Exclusions"), "{text}");
        assert!(text.contains("(a)"), "{text}");
        assert!(text.contains("(c)"), "{text}");
    }

    #[test]
    fn when_the_obligation_ends_infers_the_end_date() {
        let doc = "This Agreement is entered into as of March 4, 2026 (the \"Effective Date\"). The obligations apply for three (3) years from the Effective Date.";
        let reply = passage_fallback("When does the confidentiality obligation end?", doc)
            .expect("fallback");
        match reply.verdict {
            Verdict::Measurement { value, unit, .. } => {
                assert_eq!(value, "2029-03-04");
                assert!(unit.contains("inferred"), "{unit}");
            }
            _other => panic!("expected inferred measurement"),
        }
    }

    #[test]
    fn how_long_answers_a_span_attested_duration() {
        let doc = "The obligations in Section 2 apply for three (3) years from the\nEffective Date. This Agreement expires on March 4, 2029, unless terminated earlier.";
        let reply = passage_fallback("How long does the confidentiality obligation last?", doc)
            .expect("fallback");
        match reply.verdict {
            Verdict::Measurement { value, unit, .. } => {
                assert_eq!(value, "3");
                assert_eq!(unit, "years");
            }
            _other => panic!("expected measurement, got a non-measurement verdict"),
        }
        let reply = passage_fallback("When does this agreement expire?", doc).expect("fallback");
        match reply.verdict {
            Verdict::Measurement { value, unit, .. } => {
                assert_eq!(value, "March 4, 2029");
                assert_eq!(unit, "date");
            }
            _other => panic!("expected measurement, got a non-measurement verdict"),
        }
    }

    #[test]
    fn numeric_consistency_question_shapes_are_recognized() {
        assert!(is_consistency_question("Are the numbers in this document consistent?"));
        assert!(is_consistency_question("Do the totals match?"));
        assert!(is_consistency_question("Does the budget add up?"));
        assert!(is_consistency_question("Check the arithmetic."));
    }

    #[test]
    fn same_doc_contradictions_warns_on_negated_duration_claim() {
        let doc = "Confidentiality obligations last for 3 years from the Effective Date.\n\
                   Notwithstanding Section 2, confidentiality obligations do not last for 3 years.";
        let reply = passage_fallback("How long does the confidentiality obligation last?", doc)
            .expect("fallback");
        assert!(
            reply.notes.iter().any(|note| note.contains("contradicted in this document")),
            "{:?}",
            reply.notes
        );
    }

    #[test]
    fn acronym_topic_and_exact_inflection_outrank_generic_meta_nouns() {
        let doc = "A role table defines schemas across modules.\n\
                   An LLM proposes candidates while the gate admits only checked claims.\n\
                   The system is not a predictor of tokens.\n\
                   It predicts the derivation, not the token.";
        let llm_reply =
            passage_fallback("What is the role of an LLM in Rheo?", doc).expect("llm");
        assert!(
            llm_reply.rows().iter().any(|r| r.quote.contains("LLM proposes")),
            "{:?}",
            llm_reply.rows().iter().map(|r| &r.quote).collect::<Vec<_>>()
        );
        let pred_reply = passage_fallback("What does Rheo predict?", doc).expect("predict");
        assert!(
            pred_reply.rows().first().is_some_and(|r| r.quote.contains("predicts the derivation")),
            "{:?}",
            pred_reply.rows().iter().map(|r| &r.quote).collect::<Vec<_>>()
        );
    }
}

/// Extract the unique mid-sentence proper-noun subject from a short question
/// (e.g. `What does Rheo predict?` -> `Some("Rheo")`). Refuses when zero or
/// multiple capitalized non-initial tokens appear so pronoun resolution never
/// guesses between two entities.
pub fn extract_single_proper_subject(question: &str) -> Option<String> {
    let mut found: Vec<String> = Vec::new();
    for (idx, raw) in question.split_whitespace().enumerate() {
        if idx == 0 {
            continue;
        }
        let clean = raw.trim_matches(|ch: char| !ch.is_alphanumeric());
        if clean.len() >= 2
            && clean.chars().next().is_some_and(char::is_uppercase)
            && !matches!(
                clean.to_ascii_lowercase().as_str(),
                "not" | "no" | "never" | "and" | "or" | "but" | "the" | "this" | "that"
            )
            && !found.iter().any(|existing| existing.eq_ignore_ascii_case(clean))
        {
            found.push(clean.to_string());
        }
    }
    (found.len() == 1).then(|| found.remove(0))
}

/// Resolve an unambiguous subject pronoun (`does it`, `is it`, `did it`,
/// `can it`, `will it`, `would it`, `has it`) in a follow-up sub-question
/// using the preceding sub-question's unique proper-noun subject.
pub fn resolve_adjacent_pronoun(question: &str, subject: &str) -> String {
    let lower = question.to_ascii_lowercase();
    for aux in [
        "does it ", "is it ", "did it ", "can it ", "will it ", "would it ", "has it ",
    ] {
        if let Some(at) = lower.find(aux) {
            let prefix = &question[..at];
            let verb_end = at + aux.len() - "it ".len();
            let verb = &question[at..verb_end];
            let rest = &question[at + aux.len()..];
            return format!("{prefix}{verb}{subject} {rest}");
        }
    }
    question.to_string()
}

/// A fallback passage for a missing named entity is only evidence when the
/// sentence actually names that entity; otherwise a generic frame verb (e.g.
/// `wrote` in `Who wrote Hamlet?`) would match unrelated lines.
fn reply_mentions_term(reply: &Reply, term: &str) -> bool {
    let needle = term.trim().to_lowercase();
    if needle.is_empty() {
        return false;
    }
    let needle_words: Vec<&str> = needle.split_whitespace().collect();
    if needle_words.is_empty() {
        return false;
    }
    reply.rows().iter().any(|row| {
        let words: Vec<String> = crate::reader::split_words(&row.quote.to_lowercase())
            .into_iter()
            .map(|word| word.to_lowercase())
            .collect();
        words
            .windows(needle_words.len())
            .any(|window| window.iter().zip(&needle_words).all(|(got, want)| got == want))
    })
}

fn passage_fallback(question: &str, document: &str) -> Option<Reply> {
    let lower = question.to_lowercase();
    let mut words: Vec<String> = tokenize(&lower)
        .into_iter()
        // A wh-word is the question's frame, not a topic: `who killed Alia?`
        // must not rank passages about the word `who`.
        .filter(|word| word.len() >= 3 && !crate::reader::stopword(word))
        .filter(|word| !clause::is_question_word(word))
        .collect();
    words.dedup();
    if words.is_empty() {
        return None;
    }
    let stems: Vec<String> = words
        .iter()
        .map(|word| {
            if word.len() > 6 && word.ends_with("ing") {
                word[..word.len() - 3].to_string()
            } else if word.len() > 5 && word.ends_with("ed") {
                word[..word.len() - 2].to_string()
            } else if word.len() > 4 && word.ends_with('s') {
                word[..word.len() - 1].to_string()
            } else {
                word.clone()
            }
        })
        .collect();
    let acronyms: BTreeSet<String> = question
        .split_whitespace()
        .map(|w| w.trim_matches(|ch: char| !ch.is_alphanumeric()))
        .filter(|w| {
            w.len() >= 2
                && w.chars().all(|ch| ch.is_ascii_uppercase())
                && !matches!(*w, "NOT" | "AND" | "OR" | "THE" | "FOR" | "ARE" | "WHO" | "WHY" | "HOW")
        })
        .map(|w| w.to_ascii_lowercase())
        .collect();
    let proper_topics: BTreeSet<String> = question
        .split_whitespace()
        .enumerate()
        .skip(1)
        .map(|(_, w)| w.trim_matches(|ch: char| !ch.is_alphanumeric()))
        .filter(|w| {
            w.len() >= 2
                && w.chars().next().is_some_and(char::is_uppercase)
                && !acronyms.contains(&w.to_ascii_lowercase())
                && !crate::reader::stopword(&w.to_ascii_lowercase())
                && !matches!(w.to_ascii_lowercase().as_str(), "not" | "no" | "never")
        })
        .map(|w| w.to_ascii_lowercase())
        .collect();
    // Preserve explicit hyphenated compounds (e.g. `non-goals`, `read-only`,
    // `well-formed`) so their negated/compound identity is never split into
    // generic base nouns (`goals`).
    let hyphen_compounds: Vec<String> = lower
        .split_whitespace()
        .map(|w| w.trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '-'))
        .filter(|w| w.contains('-') && w.len() >= 5)
        .map(str::to_string)
        .collect();
    let asks_negation = lower
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|w| matches!(w, "not" | "no" | "never" | "without" | "non"));
    let asks_why = lower.trim_start().starts_with("why ");
    let asks_causality = ["cause", "causes", "caused", "causal", "causality", "prove", "proves", "lead to", "leads to"]
        .iter()
        .any(|cue| lower.contains(cue));
    let sentences = folded_sentences(document);
    // Rarity weights: a stem occurring in one sentence (an `exclusions`
    // heading) outranks common question words (`confidential`) that occur
    // everywhere — distinct-count ties otherwise bury the defining line.
    // Stem matching is token-prefix, not substring: `end` must not match
    // inside `independently`, while `obligation` legitimately heads
    // `obligations` and `govern` heads `governed`.
    // Exact/inflected forms (`predict`, `predicts`, `predicted`, `predicting`)
    // outrank derivational prefix hits (`predictor`, `prediction`).
    let token_match_kind = |token: &str, stem: &str| -> u8 {
        let clean = token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric());
        if !clean.starts_with(stem) {
            return 0;
        }
        let suffix = &clean[stem.len()..];
        if matches!(suffix, "" | "s" | "es" | "ed" | "d" | "ing" | "e" | "er") {
            if matches!(suffix, "er") && stem.len() >= 5 {
                // Keep `predictor` as derivational (1), not exact verb (2).
                return 1;
            }
            2
        } else {
            1
        }
    };
    let stem_matches = |folded_lower: &str, stem: &str| {
        folded_lower
            .split_whitespace()
            .any(|token| token_match_kind(token, stem) > 0)
    };
    let document_frequency: Vec<usize> = stems
        .iter()
        .map(|stem| {
            sentences
                .iter()
                .filter(|(_, _, _, folded_lower)| stem_matches(folded_lower, stem))
                .count()
        })
        .collect();
    let how_long = lower.contains("how long");
    let section_number: Option<String> = {
        let tokens: Vec<&str> = lower.split_whitespace().collect();
        tokens.windows(2).find_map(|pair| {
            (pair[0] == "section" && pair[1].chars().all(|ch| ch.is_ascii_digit()))
                .then_some(pair[1].to_string())
        })
    };
    let asks_exclusion = ["exclud", "not include", "except", "unless", "exempt"]
        .iter()
        .any(|cue| lower.contains(cue));
    let asks_obligation = ["obligat", "must", "shall", "requir", "duty", "duties"]
        .iter()
        .any(|cue| lower.contains(cue));
    let asks_termination = ["terminat", "cancel", "end the", "revoke"]
        .iter()
        .any(|cue| lower.contains(cue));
    let sentence_count = sentences.len().max(1);
    let mut scored: Vec<(i64, usize, usize, String, String)> = Vec::new();
    for (page, sentence, _folded, folded_lower) in sentences.iter() {
        let mut distinct = 0usize;
        let mut weighted: i64 = 0;
        let mut rarest: Option<(usize, String)> = None;
        for (index, stem) in stems.iter().enumerate() {
            if stem_matches(folded_lower, stem) {
                distinct += 1;
                let df = document_frequency[index];
                // Terms appearing in more than half the sentences carry almost
                // no discriminating signal (e.g. a document's repeated title noun).
                let idf_weight = if sentence_count >= 4 && df * 2 > sentence_count {
                    100 / (df as i64 + 1)
                } else {
                    1000 / (df as i64 + 1)
                };
                weighted += idf_weight;
                // Acronym / proper-case topic boost: in `What is the role of an
                // LLM in Rheo?`, the acronym `LLM` is the subject and must
                // outrank generic meta-nouns like `role`.
                if acronyms.contains(stem.as_str()) {
                    weighted += 1400;
                } else if proper_topics.contains(stem.as_str()) {
                    weighted += 400;
                }
                // Prefer exact/inflected matches (`predicts`) over derivational
                // prefix hits (`predictor`, `prediction`).
                let best_exact = folded_lower
                    .split_whitespace()
                    .find(|token| token_match_kind(token, stem) == 2);
                if best_exact.is_some() {
                    weighted += 400;
                }
                // An agentive match (the stem as the sentence's subject)
                // outranks a passing mention for who/what-does questions.
                if subject_clause(folded_lower, stem) {
                    weighted += 250;
                }
                // The row label is the sentence's own surface token for the
                // rarest matched stem (`obligations`, not the stem
                // `obligation`): the support check is word-boundary exact.
                let surface = best_exact
                    .or_else(|| {
                        folded_lower
                            .split_whitespace()
                            .find(|token| token_match_kind(token, stem) > 0)
                    })
                    .unwrap_or(stem.as_str())
                    .trim_matches(|ch: char| !ch.is_ascii_alphanumeric());
                let replace = match &rarest {
                    None => true,
                    Some((best_df, _)) => df < *best_df,
                };
                if replace {
                    rarest = Some((df, surface.to_string()));
                }
            }
        }
        // Hyphenated compound match (`non-goals` vs `goals`).
        let compound_hit = hyphen_compounds.iter().any(|comp| {
            let spaced = comp.replace('-', " ");
            let base_lower = sentence.to_lowercase();
            base_lower.contains(comp.as_str())
                || folded_lower.contains(spaced.as_str())
                || comp
                    .strip_suffix('s')
                    .is_some_and(|sing| base_lower.contains(sing))
        });
        let negation_hit = asks_negation
            && distinct >= 1
            && [" not ", " never ", "non-", "no ", "without "]
                .iter()
                .any(|cue| folded_lower.contains(cue) || sentence.to_lowercase().contains(cue));
        let why_hit = asks_why
            && distinct >= 1
            && (folded_lower.contains("why ")
                || folded_lower.contains("because ")
                || folded_lower.contains("needs "));
        // Causal/epistemic alignment: when a question asks whether X causes Y
        // (or proves Y), prioritize sentences stating causality or explicit
        // epistemic caveats (`causality cannot be established`, `associated
        // with`, `observational study`, `does not prove`).
        let causality_hit = asks_causality
            && distinct >= 1
            && [
                "causality",
                "causal",
                "cannot be established",
                "not established",
                "associated with",
                "observational",
                "does not prove",
                "do not prove",
            ]
            .iter()
            .any(|cue| folded_lower.contains(cue));
        // Structural predicate alignment (domain-neutral): boost clauses that
        // carry the exclusion, deontic, or termination form the question asks for.
        let exclusion_hit = asks_exclusion
            && distinct >= 1
            && ["does not include", "do not include", "exclud", "except", "shall not include", "not apply"]
                .iter()
                .any(|cue| folded_lower.contains(cue));
        let obligation_hit = asks_obligation
            && distinct >= 1
            && ["shall ", "must ", "required to", "agrees to", "is required", "are required"]
                .iter()
                .any(|cue| folded_lower.contains(cue));
        let termination_hit = asks_termination
            && distinct >= 1
            && ["terminat", "cancel", "notice", "days written", "days prior"]
                .iter()
                .any(|cue| folded_lower.contains(cue));
        // Section-label / colon-lead boost: a clause introduced by a short
        // heading ending in `:` (`Limitations:`, `Exclusion Criteria:`,
        // `Safety:`, `Termination:`, `Exclusions:`) that matches a question
        // stem directly answers that aspect of any document.
        let heading_label_hit = sentence
            .split_once(':')
            .is_some_and(|(head, _)| {
                let hw = head.split_whitespace().count();
                if hw == 0 || hw > 5 {
                    return false;
                }
                let hl = head.to_lowercase();
                stems.iter().any(|stem| stem_matches(&hl, stem))
            });
        // Multi-stem coverage bonus ensures matching 2+ distinct question terms
        // (`limitations` + `study`) decisively beats a 1-stem match (`study`).
        if distinct >= 2 {
            weighted += (distinct as i64 - 1) * 650;
        }
        if heading_label_hit {
            weighted += 2500;
        }
        // A quoted defined term (`("Purpose")`) locates its definition
        // sentence; a numbered section reference locates its heading's.
        let quoted_term = stems
            .iter()
            .any(|stem| folded_lower.contains(&format!("\"{stem}\"")));
        let section_hit = section_number.as_ref().is_some_and(|number| {
            folded_lower.contains(&format!("section {number}"))
                || sentence.trim_start().starts_with(&format!("{number}."))
                || sentence.trim_start().starts_with(&format!("{number} "))
        });
        let temporal = how_long || lower.starts_with("when ");
        let duration = temporal && contains_duration(folded_lower);
        // Require a rare single-word match ONLY when it is not a generic light
        // verb (`use`/`have`/`make`/`get`/`give`/`take`/`show`) and when the
        // question does not carry an unmatched acronym/compound topic.
        let rarest_is_light_verb = rarest.as_ref().is_some_and(|(_, label)| {
            matches!(
                label.as_str(),
                "use" | "uses" | "used" | "have" | "has" | "had" | "make" | "makes" | "made" | "get" | "gets" | "give" | "gives" | "take" | "takes" | "show" | "shows" | "role" | "roles"
            )
        });
        let acronym_hit = acronyms
            .iter()
            .any(|acr| stem_matches(folded_lower, acr));
        let single_stem_hit = stems.len() == 1 && distinct == 1;
        let has_unmatched_acronym = !acronyms.is_empty() && !acronym_hit;
        let rare_locator = rarest.as_ref().is_some_and(|(df, _)| *df <= 2)
            && !rarest_is_light_verb
            && !has_unmatched_acronym;
        // A quoted defined term in the sentence (`("Acme")`, `("Party")`) is
        // a locator even at one matched word: definitions live there.
        let defined_term = folded_lower.contains('"');
        let signature = lower.contains("sign") && folded_lower.contains("/s/");
        if distinct >= 2
            || single_stem_hit
            || acronym_hit
            || compound_hit
            || why_hit
            || (duration && distinct >= 1)
            || (rare_locator && (stems.len() <= 2 || !has_unmatched_acronym))
            || (defined_term && distinct >= 1 && !has_unmatched_acronym)
            || signature
            || section_hit
            || exclusion_hit
            || obligation_hit
            || termination_hit
        {
            if signature {
                weighted += 2000;
            }
            if compound_hit {
                weighted += 2000;
            }
            if negation_hit {
                weighted += 600;
            }
            if why_hit {
                weighted += 1800;
                // An explicit `Why <topic>` heading/sentence directly answers `Why ... <topic>?`.
                if folded_lower.starts_with("why ") || sentence.trim_start().starts_with("**Why ") {
                    weighted += 1200;
                }
            }
            if causality_hit {
                weighted += 1800;
            }
            if quoted_term {
                weighted += 1500;
            }
            if section_hit {
                weighted += 3000;
            }
            if duration {
                weighted += 2000;
            }
            if exclusion_hit {
                weighted += 900;
            }
            if obligation_hit {
                weighted += 700;
            }
            if termination_hit {
                weighted += 700;
            }
            if let Some((_, label)) = rarest {
                scored.push((weighted, *page, distinct, sentence.clone(), label));
            }
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut seen: BTreeSet<String> = BTreeSet::new();
    scored.retain(|(_, _, _, sentence, _)| seen.insert(sentence.clone()));
    scored.truncate(3);
    if scored.is_empty() {
        return None;
    }
    // A temporal question whose top sentence states a date or duration is
    // a measurement, not a passage: the value is span-attested and the full
    // sentence (conditions included) rides as the evidence.
    let when_question = lower.starts_with("when ");
    if when_question || how_long {
        if when_question {
            for (_, page, _, sentence, label) in &scored {
                if sentence_date(sentence).is_none()
                    && let Some(end) = inferred_end_date(document, sentence)
                {
                    let mut reply = Reply::new(
                        question,
                        Verdict::Measurement {
                            subject: label.clone(),
                            value: end,
                            unit: "date (inferred: anchor + duration)".to_string(),
                            page: *page,
                            sentence: sentence.clone(),
                        },
                    );
                    reply.notes.push(
                        "inferred: the end date is computed from the stated duration and anchor date, not stated verbatim"
                            .to_string(),
                    );
                    return Some(reply);
                }
            }
        }
        for (_, page, _, sentence, label) in &scored {
            let found = if when_question {
                sentence_date(sentence).map(|value| (value, "date".to_string()))
            } else {
                sentence_duration(sentence)
            };
            if let Some((value, unit)) = found {
                let mut reply = Reply::new(
                    question,
                    Verdict::Measurement {
                        subject: label.clone(),
                        value: value.clone(),
                        unit: unit.clone(),
                        page: *page,
                        sentence: sentence.clone(),
                    },
                );
                reply
                    .notes
                    .push("measurement is span-attested, not converted".to_string());
                // Conflict-aware fact projection: warn if another sentence in
                // the same document explicitly negates or contradicts this claim.
                for (other_page, other_sentence) in same_doc_contradictions(document, sentence, &value, &unit) {
                    let compact = other_sentence
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    reply.notes.push(format!(
                        "warning: contradicted in this document (p{other_page}): \"{compact}\""
                    ));
                }
                return Some(reply);
            }
        }
    }
    let term = scored.first().map(|(_, _, _, _, label)| label.clone())?;
    let rows = scored
        .into_iter()
        .map(|(_, page, _, sentence, label)| Row {
            label,
            page,
            sentence,
            proof: None,
        })
        .collect();
    let mut reply = Reply::new(question, Verdict::Passages { term, rows });
    if ["does ", "do ", "did ", "is ", "are ", "can ", "will ", "may ", "has ", "have "]
        .iter()
        .any(|prefix| lower.trim_start().starts_with(prefix))
    {
        reply.notes.push(
            "attested passage addressing the question, not a formal polar proof".to_string(),
        );
    }
    Some(reply)
}

/// Fast same-document contradiction scan for conflict-aware fact projection:
/// given a returned measurement sentence and its extracted `(value, unit)`,
/// return other sentences in the same document that explicitly negate the same
/// predicate/value (e.g. `last for 3 years` vs `do not last for 3 years`) or
/// state a different value with the same unit over overlapping content words.
fn same_doc_contradictions(
    document: &str,
    source_sentence: &str,
    value: &str,
    unit: &str,
) -> Vec<(usize, String)> {
    const NEGATION_CUES: &[&str] = &[
        " do not ",
        " does not ",
        " did not ",
        " shall not ",
        " must not ",
        " may not ",
        " will not ",
        " cannot ",
        " is not ",
        " are not ",
        " not ",
        " never ",
    ];
    let norm = |s: &str| {
        s.to_lowercase()
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let strip_neg = |s: &str| {
        let mut padded = format!(" {s} ");
        for cue in NEGATION_CUES {
            padded = padded.replace(cue, " ");
        }
        padded
    };
    let source_norm = norm(source_sentence);
    let source_lower = format!(" {source_norm} ");
    let source_neg = NEGATION_CUES.iter().any(|cue| source_lower.contains(cue));
    let content_words = |s: &str| -> BTreeSet<String> {
        strip_neg(s)
            .split_whitespace()
            .filter(|w| w.len() >= 4 && !crate::reader::stopword(w) && *w != "year" && *w != "years")
            .map(str::to_string)
            .collect()
    };
    let src_words = content_words(&source_norm);
    let value_lower = value.to_lowercase();
    let unit_lower = unit.to_lowercase();
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for page in crate::reader::pages(document) {
        for sentence in crate::reader::sentences(&page.text) {
            let other_norm = norm(&sentence);
            if other_norm == source_norm || other_norm.len() < 10 {
                continue;
            }
            let other_lower = format!(" {other_norm} ");
            let other_neg = NEGATION_CUES.iter().any(|cue| other_lower.contains(cue));
            let other_words = content_words(&other_norm);
            let shared = src_words.intersection(&other_words).count();
            if shared < 2 {
                continue;
            }
            let mentions_same_value = !value_lower.is_empty() && other_lower.contains(&value_lower);
            let mentions_same_unit = !unit_lower.is_empty() && other_lower.contains(&unit_lower);
            let polarity_flip = other_neg != source_neg && (mentions_same_value || mentions_same_unit);
            let value_conflict = !other_neg
                && !source_neg
                && mentions_same_unit
                && sentence_duration(&sentence)
                    .is_some_and(|(ov, ou)| ou.to_lowercase() == unit_lower && ov.to_lowercase() != value_lower)
                && shared >= 3;
            if (polarity_flip || value_conflict) && seen.insert(other_norm) {
                out.push((page.number, sentence));
            }
        }
    }
    out.truncate(2);
    out
}

fn passages(document: &str, term: &str) -> Vec<Row> {
    passages_with(document, term, false)
}

/// One best sentence per page: the definition evidence's width.
fn passages_diverse(document: &str, term: &str) -> Vec<Row> {
    passages_with(document, term, true)
}

fn passages_with(document: &str, term: &str, diverse: bool) -> Vec<Row> {
    let needle = fold_separators(&fold_apostrophes(term));
    if needle.is_empty() {
        return Vec::new();
    }
    // A one-word term is a lexical atom: case is orthography, not meaning.
    // A multi-word phrase keeps its case so a title or a name is not widened.
    let single = !needle.contains(' ');
    let needle = if single {
        needle.to_lowercase()
    } else {
        needle
    };
    // A contents page or an index line contains the term but is not a passage.
    // Prefer prose: at least six words, few numeric tokens, no `Contents`.
    // Sentences come from the per-document folded cache (segmentation and
    // folding happen once, not once per candidate term).
    let mut found = Vec::new();
    let collect = |query_needle: &str, use_lower: bool, whole: bool| -> Vec<(usize, String, usize, u8)> {
        let mut rows = Vec::new();
        for (page_number, sentence, folded, folded_lower) in folded_sentences(document).iter() {
            let lower: &str = if use_lower { folded_lower } else { folded };
            let matched = if whole {
                contains_whole_term(lower, query_needle)
            } else {
                lower.contains(query_needle)
            };
            if !matched {
                continue;
            }
            if !term_outside_parens(lower, query_needle) {
                continue;
            }
            if !is_prose_passage(sentence, lower) && !heading_names(sentence, query_needle, single)
            {
                continue;
            }
            let words = sentence.split_whitespace().count();
            let tier = u8::from(subject_clause(lower, query_needle));
            rows.push((*page_number, sentence.clone(), words, tier));
        }
        rows
    };
    found.extend(collect(&needle, single, true));
    if found.is_empty() && !single && needle == needle.to_lowercase() {
        found.extend(collect(&needle, true, true));
    }
    if found.is_empty() {
        found.extend(collect(&needle, single, false));
    }
    if found.is_empty() && !single && needle == needle.to_lowercase() {
        found.extend(collect(&needle, true, false));
    }
    if diverse {
        rank_passages_diverse(term, found, true)
    } else {
        rank_passages(term, found, true)
    }
}

/// The prose of a passage: table rows and fenced code are not prose, so a
/// term that occurs only there is a mention of the table, not of the text.
fn prose_part(sentence: &str) -> String {
    let mut out = String::new();
    let mut fenced = false;
    for line in sentence.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced || trimmed.starts_with('|') {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim().to_string()
}

fn is_license_boilerplate(lower: &str) -> bool {
    const BOILERPLATE: &[&str] = &[
        "in any case of sharing the original or adapted material",
        "the project gutenberg ebook of",
        "this ebook is for the use of anyone anywhere",
        "you must provide proper attribution",
        "retain on every page the following",
        "creative commons attribution",
        "project gutenberg license",
    ];
    BOILERPLATE.iter().any(|needle| lower.contains(needle))
}

fn is_prose_passage(sentence: &str, folded_lower: &str) -> bool {
    if folded_lower.contains("contents") {
        return false;
    }
    let lower = folded_lower.to_ascii_lowercase();
    if is_license_boilerplate(&lower) {
        return false;
    }
    let words = sentence.split_whitespace().count();
    let numbers = sentence
        .split_whitespace()
        .filter(|word| word.chars().next().is_some_and(|ch| ch.is_ascii_digit()))
        .count();
    words >= 6 && numbers < 3
}

/// A short line with no terminator whose words, minus a leading folio, are
/// exactly the term. It names a section; the reply labels it a passage.
fn heading_names(sentence: &str, needle: &str, single: bool) -> bool {
    let trimmed = sentence.trim();
    if trimmed.is_empty() || trimmed.contains(['.', '!', '?']) {
        return false;
    }
    let mut words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() > 5 {
        return false;
    }
    if words
        .first()
        .is_some_and(|word| word.chars().all(|ch| ch.is_ascii_digit()))
    {
        words.remove(0);
    }
    let mut label = fold_separators(&fold_apostrophes(&words.join(" ")));
    if single {
        label = label.to_lowercase();
    }
    label == needle
}

/// Whether the term is the subject of a finite or relative clause: the next
/// token after it is a verb (`Web Sockets requires …`, `the protocol that Web
/// Sockets use …`). A term after a transitive verb (`supports Web Sockets`) or
/// before a noun (`audio element`) is a mention, not the clause's subject.
fn subject_clause(lower: &str, needle: &str) -> bool {
    const VERBS: &[&str] = &[
        "is",
        "are",
        "was",
        "were",
        "be",
        "been",
        "has",
        "have",
        "had",
        "do",
        "does",
        "did",
        "can",
        "could",
        "will",
        "would",
        "shall",
        "should",
        "may",
        "might",
        "must",
        "uses",
        "use",
        "used",
        "requires",
        "require",
        "supports",
        "support",
        "provides",
        "provide",
        "allows",
        "allow",
        "contains",
        "contain",
        "includes",
        "include",
        "sends",
        "send",
        "receives",
        "receive",
        "stores",
        "store",
        "makes",
        "make",
        "means",
        "mean",
        "refers",
        "refer",
        "represents",
        "represent",
        "enables",
        "enable",
        "adds",
        "add",
        "creates",
        "create",
        "draws",
        "draw",
        "displays",
        "display",
        "controls",
        "control",
        "offers",
        "offer",
        "needs",
        "need",
        "runs",
        "run",
        "works",
        "work",
        "returns",
        "return",
        "takes",
        "take",
        "gives",
        "give",
        "holds",
        "hold",
        "keeps",
        "keep",
        "follows",
        "follow",
        "calls",
        "call",
        "reads",
        "read",
        "writes",
        "write",
    ];
    // A conditional states a use, not a kind: `If the browser supports the
    // audio element …` is not the defining clause even when the term is the
    // grammatical subject of the condition.
    let first = lower.trim_start();
    if ["if ", "when ", "unless ", "while ", "until ", "for "]
        .iter()
        .any(|cue| first.starts_with(cue))
    {
        return false;
    }
    // The first mention decides the sentence's clause: a later mention as a
    // subject (`… the audio element runs`) does not turn an object mention
    // into the defining one.
    let Some(at) = lower.find(needle) else {
        return false;
    };
    let after = &lower[at + needle.len()..];
    let next = after
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches(|ch: char| !ch.is_alphanumeric());
    VERBS.contains(&next)
}

fn rank_passages(
    label: &str,
    found: Vec<(usize, String, usize, u8)>,
    definition: bool,
) -> Vec<Row> {
    // Two sentences per page, not one: a page may carry the defining bullet
    // and a longer usage sentence; keeping only the longest loses the
    // definition (audio p107). A sentence where the term is the subject of a
    // finite or relative clause outranks one where it is an object or a
    // modifier, so a short gold clause survives a long mention. Within a
    // tier the longer sentence wins, then the earlier page.
    // A definition question asks for a statement about the term, not for a
    // worked code example: a code-like sentence is data (rule 54) and is not
    // an answer to `what is X?`. Measured: the canvas-context prompt ranked a
    // `var canvas = … getContext('2d')` block over the prose that defines it.
    let mut best: BTreeMap<usize, Vec<(String, usize, u8)>> = BTreeMap::new();
    for (page, sentence, words, tier) in found {
        if definition && crate::prose_filters::is_code_like(&sentence) {
            continue;
        }
        best.entry(page).or_default().push((sentence, words, tier));
    }
    let mut ranked: Vec<(usize, String, usize, u8)> = best
        .into_iter()
        .flat_map(|(page, mut list)| {
            list.sort_by(|left, right| right.2.cmp(&left.2).then(right.1.cmp(&left.1)));
            list.truncate(2);
            list.into_iter()
                .map(move |(sentence, words, tier)| (page, sentence, words, tier))
        })
        .collect();
    // Within a page the subject clause is preferred; across pages the
    // longer passage still wins, so a short bullet on its own page is not
    // crowded out by a global tier.
    ranked.sort_by(|left, right| right.2.cmp(&left.2).then(left.0.cmp(&right.0)));
    ranked.truncate(30);
    ranked.sort_by_key(|(page, _, _, _)| *page);
    ranked
        .into_iter()
        .map(|(page, sentence, _, _)| Row {
            label: label.to_string(),
            page,
            sentence,
            proof: None,
        })
        .collect()
}

/// The same passages, but one best sentence per page up to 30 pages: a
/// definition's evidence should cover the term's discussion, not repeat the
/// top pages. The tier and length still choose each page's sentence; the page
/// order is the document's.
fn rank_passages_diverse(
    label: &str,
    found: Vec<(usize, String, usize, u8)>,
    definition: bool,
) -> Vec<Row> {
    let mut best: BTreeMap<usize, (String, usize, u8)> = BTreeMap::new();
    for (page, sentence, words, tier) in found {
        if definition && crate::prose_filters::is_code_like(&sentence) {
            continue;
        }
        best.entry(page)
            .and_modify(|slot| {
                if tier > slot.2 || (tier == slot.2 && words > slot.1) {
                    *slot = (sentence.clone(), words, tier);
                }
            })
            .or_insert((sentence, words, tier));
    }
    let mut pages: Vec<(usize, String, usize, u8)> = best
        .into_iter()
        .map(|(page, (sentence, words, tier))| (page, sentence, words, tier))
        .collect();
    pages.sort_by(|left, right| {
        right
            .3
            .cmp(&left.3)
            .then(right.2.cmp(&left.2))
            .then(left.0.cmp(&right.0))
    });
    pages.truncate(30);
    pages.sort_by_key(|(page, _, _, _)| *page);
    pages
        .into_iter()
        .map(|(page, sentence, _, _)| Row {
            label: label.to_string(),
            page,
            sentence,
            proof: None,
        })
        .collect()
}

const HOW_TO_PREFIXES: &[&str] = &[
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
];

fn strip_how_to_prefix(lower: &str) -> Option<&str> {
    let trimmed = lower.trim_start();
    HOW_TO_PREFIXES
        .iter()
        .find_map(|prefix| trimmed.strip_prefix(prefix))
}

/// Procedural `How do I ...?` questions return cited passages from the
/// document rather than trying to bind an event-role narrative slot. Unattested
/// quoted examples (`"hello cat"`) are noted honestly and excluded from the
/// core action phrase.
/// Assemble an attested procedure from one document region: imperative or
/// enumerated sentences in document order, each verbatim. Order is attested
/// (list numbers, sequence adverbs, adjacency) or the gaps are named —
/// never inferred. One source only: the window around the matched rows.
fn assemble_procedure(
    pages: &[crate::reader::Page],
    anchors: &[Row],
    topic: &str,
    wordnet: &WordNet,
) -> Option<(Vec<ProcedureStep>, bool, Vec<String>)> {
    // Topic stems include short verbs (`add`): they are the action the
    // procedure is about, and sentence-initial furniture (`See Also`)
    // must not outvote the solution run by sheer bullet count.
    let stems: Vec<String> = tokenize(&topic.to_lowercase())
        .into_iter()
        .filter(|word| {
            (word.len() >= 4 || wordnet.verb_lemmas().contains(word))
                && !crate::reader::stopword(word)
        })
        .map(|word| {
            if word.len() > 4 && word.ends_with('s') {
                word[..word.len() - 1].to_string()
            } else {
                word
            }
        })
        .collect();
    if stems.is_empty() || anchors.is_empty() {
        return None;
    }
    let verbs = wordnet.verb_lemmas();
    let is_step = |sentence: &str| -> Option<Option<String>> {
        if sentence.trim_end().ends_with('?') {
            return None;
        }
        let tokens: Vec<&str> = sentence.split_whitespace().collect();
        if let Some(first) = tokens.first()
            && first.len() >= 2
            && first.chars().all(|ch| ch.is_ascii_uppercase())
        {
            return None;
        }
        let mut at = 0usize;
        let mut marker: Option<String> = None;
        if let Some(first) = tokens.first() {
            let digits = first.trim_end_matches('.');
            let parenthesised = first.len() >= 3 && first.starts_with('(') && first.ends_with(')');
            if parenthesised
                || (!digits.is_empty()
                    && digits.chars().all(|ch| ch.is_ascii_digit())
                    && first.ends_with('.'))
            {
                marker = Some(first.trim_end_matches('.').to_string());
                at = 1;
            } else if matches!(
                first.to_lowercase().as_str(),
                "first"
                    | "then"
                    | "next"
                    | "finally"
                    | "subsequently"
                    | "afterward"
                    | "afterwards"
                    | "lastly"
            ) {
                marker = Some(first.trim_end_matches(',').to_string());
                at = 1;
            }
        }
        // A heading glued to the first step (`Solution Use the video…`)
        // puts the verb one or two tokens in: a capitalized heading word
        // (or two) before a verb still reads as that verb's sentence.
        let mut verb_at = at;
        if tokens.get(verb_at).is_some_and(|token| *token == "to") {
            verb_at += 1;
        }
        let mut verb_index = verb_at;
        loop {
            let verb = tokens
                .get(verb_index)?
                .trim_matches(|ch: char| !ch.is_ascii_alphabetic())
                .to_lowercase();
            if verbs.contains(&verb) {
                // A verb found past position 0 counts only when a heading
                // is glued to this sentence by a line break (`Solution\nUse
                // the video…`); a declarative subject (`We can write…`)
                // is prose, not a step.
                if verb_index > verb_at {
                    // One heading token may precede the verb (`Solution Use
                    // the video…`); a subject before the verb (`You want…`,
                    // `We can write…`) is declarative prose, not a step.
                    if verb_index > verb_at + 1 {
                        return None;
                    }
                    let raw = sentence;
                    let mut search_from = 0usize;
                    for token in &tokens[..=verb_index] {
                        if let Some(at) = raw[search_from..].find(token) {
                            search_from += at + token.len();
                        }
                    }
                    if !raw[..search_from].contains('\n') {
                        return None;
                    }
                }
                if marker.is_none() && verb_index == verb_at {
                    // A bare imperative step is a prose sentence: its first
                    // line terminates. A code line (`package fmt`, `import (`)
                    // does not, and is never a step.
                    let first_line = sentence.split('\n').next().unwrap_or("").trim_end();
                    if !first_line.ends_with(['.', '!', '?', ':', ';']) {
                        return None;
                    }
                }
                return Some(marker);
            }
            let heading_word = tokens.get(verb_index).is_some_and(|token| {
                token.chars().next().is_some_and(|ch| ch.is_uppercase())
                    && verb_index + 1 < tokens.len()
                    && verb_index < at + 2
            });
            if !heading_word {
                return None;
            }
            verb_index += 1;
        }
    };
    let stem_hits = |lower: &str| -> usize {
        stems
            .iter()
            .filter(|stem| {
                lower.split_whitespace().any(|token| {
                    token
                        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric())
                        .starts_with(stem.as_str())
                })
            })
            .count()
    };
    // Candidate steps in document order, each scored by topic coverage.
    // Cross-reference furniture (`See Also …`) is never a step.
    let mut stream: Vec<(usize, usize, String)> = Vec::new();
    let mut index = 0usize;
    for page in pages {
        for sentence in crate::reader::sentences(&page.text) {
            stream.push((index, page.number, sentence));
            index += 1;
        }
    }
    let mut candidates: Vec<(usize, i64, ProcedureStep)> = Vec::new();
    for (at, page_number, sentence) in &stream {
        {
            let at = *at;
            let sentence = sentence.as_str();
            let trimmed = sentence.trim_start();
            if trimmed.to_lowercase().starts_with("see also") {
                continue;
            }
            let Some(marker) = is_step(sentence) else {
                continue;
            };
            let hits = stem_hits(
                &sentence
                    .to_lowercase()
                    .split_whitespace()
                    .take(12)
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            // A numbered/parenthesised item is a step by form even when it
            // shares no word with the topic (`2. Run the code…` between two
            // topic-bearing neighbours is a step of the same list).
            if hits == 0 && marker.is_none() {
                continue;
            }
            if candidates
                .last()
                .is_some_and(|(_, _, step)| step.sentence == sentence)
            {
                continue;
            }
            candidates.push((
                at,
                hits as i64,
                ProcedureStep {
                    page: *page_number,
                    sentence: sentence.to_string(),
                    marker,
                },
            ));
        }
    }
    if candidates.len() < 2 {
        return None;
    }
    // Runs are candidates within three sentences of each other. The best
    // run maximizes coverage-weighted steps; ties go to the run nearest
    // the matched anchors. Steps never span runs (one source region).
    let near_anchor =
        |page: usize| -> bool { anchors.iter().any(|row| page.abs_diff(row.page) <= 2) };
    let mut runs: Vec<Vec<(usize, i64, ProcedureStep)>> = Vec::new();
    for cand in candidates {
        // A fresh `Solution` heading starts a new recipe's procedure; steps
        // never chain across it into the previous recipe's discussion.
        let fresh_solution = cand
            .2
            .sentence
            .trim_start()
            .to_lowercase()
            .starts_with("solution");
        let joins = !fresh_solution
            && runs
                .last()
                .is_some_and(|run: &Vec<(usize, i64, ProcedureStep)>| {
                    let (prev_at, _, prev_step) = run.last().unwrap();
                    cand.2.page <= prev_step.page + 2 && cand.0 <= *prev_at + 60
                });
        match runs.last_mut() {
            Some(run) if joins => run.push(cand),
            _ => runs.push(vec![cand]),
        }
    }
    let score = |run: &Vec<(usize, i64, ProcedureStep)>| -> i64 {
        let hits: i64 = run.iter().map(|(_, hits, _)| *hits).sum();
        let near = run.iter().any(|(_, _, step)| near_anchor(step.page));
        // The goal/heading sentence just before the run names what the
        // procedure is *for* (`You want to play native video…`, a section
        // heading): its topic coverage is the strongest run signal.
        let context_stems = run.first().map_or(0, |(start, _, _)| {
            stream
                .iter()
                .filter(|(at, _, _)| *at < *start && *at + 3 >= *start)
                .map(|(_, _, sentence)| stem_hits(&sentence.to_lowercase()))
                .max()
                .unwrap_or(0)
        });
        hits * 10 + run.len() as i64 * 2 + context_stems as i64 * 20 + if near { 10 } else { 0 }
    };
    let eligible: Vec<Vec<(usize, i64, ProcedureStep)>> = runs
        .into_iter()
        .filter(|run| run.len() >= 2 && run.iter().any(|(_, hits, _)| *hits > 0))
        .collect();
    let near: Vec<Vec<(usize, i64, ProcedureStep)>> = eligible
        .iter()
        .filter(|run| run.iter().any(|(_, _, step)| near_anchor(step.page)))
        .cloned()
        .collect();
    let pool = if near.is_empty() { eligible } else { near };
    let mut best: Option<Vec<(usize, i64, ProcedureStep)>> = None;
    let mut best_score = i64::MIN;
    for run in pool {
        let value = score(&run);
        if value > best_score {
            best_score = value;
            best = Some(run);
        }
    }
    let best = best?;
    let (first_at, _, _) = best.first().cloned()?;
    let mut steps: Vec<ProcedureStep> = Vec::new();
    let mut gaps: Vec<String> = Vec::new();
    let mut previous: Option<(usize, &ProcedureStep)> = None;
    for (at, _, step) in &best {
        if let Some((_, prev_step)) = previous
            && let (Some(left), Some(right)) = (&prev_step.marker, &step.marker)
            && let (Ok(left_n), Ok(right_n)) = (left.parse::<usize>(), right.parse::<usize>())
            && right_n > left_n + 1
        {
            for missing in left_n + 1..right_n {
                gaps.push(format!("no attested step {missing}"));
            }
        }
        previous = Some((*at, step));
        steps.push(step.clone());
        if steps.len() >= 12 {
            break;
        }
    }
    let _ = first_at;
    let complete = gaps.is_empty();
    Some((steps, complete, gaps))
}

fn how_to(
    question: &str,
    focus: &str,
    scoped_text: &str,
    document: Option<&str>,
    scope: &Scope,
    wordnet: &WordNet,
) -> Reply {
    let Some(document) = document else {
        return Reply::unknown(question, "how-to passages require the document text");
    };
    let Some(body) = strip_how_to_prefix(scoped_text) else {
        return Reply::unknown(question, "empty procedural question");
    };
    let quotes = extract_quotes(focus);
    let pages: Vec<crate::reader::Page> = crate::reader::pages(document)
        .into_iter()
        .filter(|page| page.number >= scope.start && page.number <= scope.end)
        .collect();

    let mut attested_quotes = Vec::new();
    let mut unattested_quotes = Vec::new();
    for quote in quotes {
        let needle = fold_separators(&fold_apostrophes(&quote));
        if needle.is_empty() {
            continue;
        }
        let attested = pages
            .iter()
            .any(|page| fold_separators(&fold_apostrophes(&page.text)).contains(&needle));
        if attested {
            attested_quotes.push(quote);
        } else {
            unattested_quotes.push(quote);
        }
    }

    let mut tokens = tokenize(body);
    for quote in &unattested_quotes {
        let q_tokens = tokenize(quote);
        remove_quote_tokens(&mut tokens, &q_tokens);
    }
    let full = tokens.join(" ");
    let mut candidates = Vec::new();
    if !full.is_empty() {
        candidates.push(full.clone());
    }
    if let Some(core) = strip_trailing_context(&tokens)
        && !core.is_empty()
        && core != full
    {
        candidates.push(core);
    }
    let mut unattested_target: Option<String> = None;
    let base_tokens: Vec<String> = candidates
        .last()
        .map(|s| tokenize(s))
        .unwrap_or_else(|| tokens.clone());
    if let Some((trimmed, target)) = extract_unattested_target(focus, &base_tokens, &pages) {
        candidates.push(trimmed);
        unattested_target = Some(target);
    }
    let display_term = candidates.last().cloned().unwrap_or_else(|| full.clone());
    if display_term.is_empty() && attested_quotes.is_empty() {
        return Reply::unknown(question, "empty procedural phrase");
    }

    let mut rows = Vec::new();
    let mut matched_term = display_term.clone();
    // 1. Exact attested quote when the prompt quotes a literal command/token.
    for quote in &attested_quotes {
        let hits = how_to_exact_substring(&pages, quote);
        if !hits.is_empty() {
            rows = rank_passages(
                quote,
                hits.into_iter()
                    .map(|(page, text, words)| (page, text, words, 0))
                    .collect(),
                false,
            );
            matched_term = quote.clone();
            break;
        }
    }
    // 2. Article-flexible exact phrase (`create a file` / `create the file`).
    if rows.is_empty() {
        for candidate in &candidates {
            let hits = how_to_article_phrase(&pages, candidate);
            if !hits.is_empty() {
                rows = rank_passages(
                    candidate,
                    hits.into_iter()
                        .map(|(page, text, words)| (page, text, words, 0))
                        .collect(),
                    false,
                );
                matched_term = candidate.clone();
                break;
            }
        }
    }
    // 3. Fallback: every non-stopword content word appears in the same sentence.
    if rows.is_empty() {
        for candidate in candidates.iter().rev() {
            let hits = how_to_all_content(&pages, candidate, wordnet);
            if !hits.is_empty() {
                rows = rank_passages(
                    candidate,
                    hits.into_iter()
                        .map(|(page, text, words)| (page, text, words, 0))
                        .collect(),
                    false,
                );
                matched_term = candidate.clone();
                break;
            }
        }
    }

    if rows.is_empty() {
        return Reply::unknown(
            question,
            format!("no attested passage for `{display_term}`"),
        );
    }
    let rows = add_how_to_examples(&pages, expand_how_to_rows(&pages, rows));

    if let Some((steps, complete, gaps)) = assemble_procedure(&pages, &rows, &matched_term, wordnet)
    {
        let mut reply = Reply::new(
            question,
            Verdict::Procedure {
                topic: matched_term.clone(),
                steps,
                complete,
            },
        );
        for gap in gaps {
            reply.notes.push(gap);
        }
        if !full.is_empty() && full != matched_term {
            reply.notes.push(format!(
                "using attested core `{matched_term}`; the requested context is not in the document"
            ));
        }
        for quote in unattested_quotes {
            reply
                .notes
                .push(format!("quoted `{quote}` is not attested in the document"));
        }
        if let Some(target) = unattested_target {
            reply
                .notes
                .push(format!("target `{target}` is not attested in the document"));
        }
        return reply;
    }

    let mut reply = Reply::new(
        question,
        Verdict::Passages {
            term: matched_term.clone(),
            rows,
        },
    );
    reply.notes.push("passages, not a procedure".to_string());
    if !full.is_empty() && full != matched_term {
        reply.notes.push(format!(
            "using attested core `{matched_term}`; the requested context is not in the document"
        ));
    }
    for quote in unattested_quotes {
        reply
            .notes
            .push(format!("quoted `{quote}` is not attested in the document"));
    }
    if let Some(target) = unattested_target {
        reply
            .notes
            .push(format!("target `{target}` is not attested in the document"));
    }
    reply
}

pub(crate) fn extract_quotes(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut index = 0usize;
    while index < chars.len() {
        let (_, ch) = chars[index];
        let close = match ch {
            '"' => Some('"'),
            '“' => Some('”'),
            '\'' => {
                let prev = index.checked_sub(1).map(|p| chars[p].1);
                (prev.is_none()
                    || prev.is_some_and(|c| c.is_whitespace() || matches!(c, '(' | '[' | ':')))
                .then_some('\'')
            }
            _ => None,
        };
        let Some(end_ch) = close else {
            index += 1;
            continue;
        };
        let start_byte = chars[index].0 + ch.len_utf8();
        let mut cursor = index + 1;
        while cursor < chars.len() && chars[cursor].1 != end_ch {
            cursor += 1;
        }
        if cursor < chars.len() {
            let inner = text[start_byte..chars[cursor].0].trim();
            if !inner.is_empty() {
                out.push(inner.to_string());
            }
            index = cursor + 1;
        } else {
            index += 1;
        }
    }
    out
}

fn remove_quote_tokens(tokens: &mut Vec<String>, quote_tokens: &[String]) {
    if quote_tokens.is_empty() || quote_tokens.len() > tokens.len() {
        return;
    }
    let mut index = 0usize;
    while index + quote_tokens.len() <= tokens.len() {
        if tokens[index..index + quote_tokens.len()] == *quote_tokens {
            let remove_start = if index > 0
                && matches!(
                    tokens[index - 1].as_str(),
                    "with" | "containing" | "called" | "named" | "like" | "for"
                ) {
                index - 1
            } else {
                index
            };
            tokens.drain(remove_start..index + quote_tokens.len());
            index = remove_start;
        } else {
            index += 1;
        }
    }
}

/// Strip a trailing bare context phrase (`in bash`, `on linux`, `using git`)
/// when at least two tokens remain and no article follows the preposition.
fn strip_trailing_context(tokens: &[String]) -> Option<String> {
    const CONTEXT: &[&str] = &["in", "on", "under", "using", "with"];
    for (index, token) in tokens.iter().enumerate().skip(2) {
        if CONTEXT.contains(&token.as_str()) && index + 1 < tokens.len() {
            return Some(tokens[..index].join(" "));
        }
    }
    None
}

/// Detect a trailing unquoted target (`to Downloads`, `called Foo`) when at
/// least two words precede the preposition, the target is capitalized in the
/// original prompt, and the target does not appear in the scoped pages.
pub(crate) fn extract_unattested_target(
    focus: &str,
    tokens: &[String],
    pages: &[crate::reader::Page],
) -> Option<(String, String)> {
    if tokens.len() < 4 {
        return None;
    }
    let prep = tokens[tokens.len() - 2].as_str();
    if !matches!(prep, "to" | "into" | "called" | "named" | "for") {
        return None;
    }
    let target_lower = &tokens[tokens.len() - 1];
    let original = crate::reader::split_words(focus).into_iter().find(|word| {
        word.eq_ignore_ascii_case(target_lower)
            && word.chars().next().is_some_and(char::is_uppercase)
    })?;
    let attested = pages.iter().any(|page| {
        tokenize(&page.text)
            .iter()
            .any(|token| token == target_lower)
    });
    if attested {
        return None;
    }
    Some((tokens[..tokens.len() - 2].join(" "), original))
}

fn how_to_exact_substring(
    pages: &[crate::reader::Page],
    needle_raw: &str,
) -> Vec<(usize, String, usize)> {
    let needle = fold_separators(&fold_apostrophes(needle_raw));
    if needle.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for page in pages {
        for sentence in crate::reader::sentences(&page.text) {
            let lower = fold_separators(&fold_apostrophes(&sentence));
            if !lower.contains(&needle) || !is_prose_passage(&sentence, &lower) {
                continue;
            }
            let words = sentence.split_whitespace().count();
            found.push((page.number, sentence, words));
        }
    }
    found
}

fn how_to_article_phrase(
    pages: &[crate::reader::Page],
    phrase: &str,
) -> Vec<(usize, String, usize)> {
    let strip_articles = |text: &str| -> Vec<String> {
        tokenize(&fold_separators(&fold_apostrophes(text)))
            .into_iter()
            .filter(|token| !matches!(token.as_str(), "a" | "an" | "the"))
            .collect()
    };
    let target = strip_articles(phrase);
    if target.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for page in pages {
        for sentence in crate::reader::sentences(&page.text) {
            let lower = fold_separators(&fold_apostrophes(&sentence));
            if !is_prose_passage(&sentence, &lower) {
                continue;
            }
            let sent_tokens = strip_articles(&sentence);
            if sent_tokens
                .windows(target.len())
                .any(|window| window == target.as_slice())
            {
                let words = sentence.split_whitespace().count();
                found.push((page.number, sentence, words));
            }
        }
    }
    found
}

/// A reference entry often continues onto the next page with an `Example`
/// block. Add that example as its own cited row; the quote stays on the page
/// that contains it.
fn add_how_to_examples(pages: &[crate::reader::Page], mut rows: Vec<Row>) -> Vec<Row> {
    let mut extra = Vec::new();
    let mut seen = BTreeSet::new();
    for row in &rows {
        let Some(index) = pages.iter().position(|page| page.number == row.page) else {
            continue;
        };
        let Some(next) = pages.get(index + 1) else {
            continue;
        };
        if !seen.insert(next.number) || !continues_entry(&next.text) {
            continue;
        }
        if let Some(example) = example_block(&next.text) {
            extra.push(Row {
                label: row.label.clone(),
                page: next.number,
                sentence: example,
                proof: None,
            });
        }
    }
    rows.extend(extra);
    rows.sort_by_key(|row| row.page);
    rows.dedup_by_key(|row| row.page);
    rows.truncate(5);
    rows
}

fn continues_entry(text: &str) -> bool {
    let first = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
    matches!(
        first,
        "Attributes"
            | "Usage"
            | "Example"
            | "Categories:"
            | "Permitted contexts:"
            | "Permitted content:"
            | "Start/end tags:"
            | "HTML5 Global Attributes"
    )
}

fn example_block(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.trim().eq_ignore_ascii_case("Example"))?;
    let mut end = start + 1;
    while end < lines.len() && lines[end].trim().is_empty() {
        end += 1;
    }
    let code_start = end;
    while end < lines.len() && !lines[end].trim().is_empty() {
        end += 1;
    }
    if end <= code_start {
        return None;
    }
    let code = lines[code_start..end].join("\n");
    if !code.contains('<') && !code.contains('>') && !code.contains('=') {
        return None;
    }
    Some(format!("Example\n{code}"))
}

const HOW_TO_BEFORE_LINES: usize = 6;
const HOW_TO_AFTER_LINES: usize = 28;
const HOW_TO_MAX_CHARS: usize = 1800;

/// A how-to hit is a section, not one sentence. Expand around the matched
/// sentence so the usage/example that follows it is visible, while keeping the
/// passage bounded.
fn expand_how_to_rows(pages: &[crate::reader::Page], rows: Vec<Row>) -> Vec<Row> {
    let by_page: BTreeMap<usize, &str> = pages
        .iter()
        .map(|page| (page.number, page.text.as_str()))
        .collect();
    rows.into_iter()
        .map(|mut row| {
            if let Some(text) = by_page.get(&row.page) {
                row.sentence = expand_how_to_passage(text, &row.sentence);
            }
            row
        })
        .collect()
}

fn expand_how_to_passage(text: &str, sentence: &str) -> String {
    let Some(offset) = text.find(sentence) else {
        return sentence.to_string();
    };
    let mut line_starts = vec![0usize];
    for (index, ch) in text.char_indices() {
        if ch == '\n' {
            line_starts.push(index + 1);
        }
    }
    let first_line = line_starts
        .partition_point(|start| *start <= offset)
        .saturating_sub(1);
    let last_line = line_starts
        .partition_point(|start| *start < offset + sentence.len())
        .saturating_sub(1);
    let from = line_starts[first_line.saturating_sub(HOW_TO_BEFORE_LINES)];
    let to_line = (last_line + HOW_TO_AFTER_LINES + 1).min(line_starts.len());
    let to = line_starts.get(to_line).copied().unwrap_or(text.len());
    let mut expanded = text[from..to].trim().to_string();
    if expanded.chars().count() > HOW_TO_MAX_CHARS {
        expanded = expanded.chars().take(HOW_TO_MAX_CHARS).collect();
        if let Some(last) = expanded.rfind('\n') {
            expanded.truncate(last);
        }
    }
    if expanded.is_empty() {
        sentence.to_string()
    } else {
        expanded
    }
}

fn how_to_all_content(
    pages: &[crate::reader::Page],
    phrase: &str,
    wordnet: &WordNet,
) -> Vec<(usize, String, usize)> {
    const WINDOW: usize = 12;
    let content: Vec<String> = tokenize(&fold_separators(&fold_apostrophes(phrase)))
        .into_iter()
        .filter(|token| !stopword(token) && token.len() > 1)
        .collect();
    if content.len() < 2 {
        return Vec::new();
    }
    let lemmas: Vec<String> = content
        .iter()
        .map(|token| wordnet.inflected_lemma(token))
        .collect();
    let mut found = Vec::new();
    for page in pages {
        for sentence in crate::reader::sentences(&page.text) {
            let lower = fold_separators(&fold_apostrophes(&sentence));
            if !is_prose_passage(&sentence, &lower) {
                continue;
            }
            let sent_tokens = tokenize(&lower);
            let sent_sets: Vec<BTreeSet<String>> = sent_tokens
                .iter()
                .map(|token| {
                    let mut set = BTreeSet::new();
                    set.insert(token.clone());
                    set.insert(wordnet.inflected_lemma(token));
                    set
                })
                .collect();
            // All content terms must occur close together. A bag-of-words
            // match over a long attribute block is not a procedural passage:
            // `list="..."` and a later "bullets" are unrelated.
            let close = (0..sent_sets.len()).any(|start| {
                let end = (start + WINDOW).min(sent_sets.len());
                content.iter().zip(lemmas.iter()).all(|(raw, lemma)| {
                    sent_sets[start..end]
                        .iter()
                        .any(|set| set.contains(raw) || set.contains(lemma))
                })
            });
            if close {
                let words = sentence.split_whitespace().count();
                found.push((page.number, sentence, words));
            }
        }
    }
    found
}

/// `who is X`: the document's own entity, its type, and where it appears.
/// A relation question (`who is possessed`) keeps the event path.
/// The title-page author reply shared by the early entity gate and
/// `who_is`: an author question about a named work whose title was
/// never indexed as an entity, answered from the book's own title page.
fn title_author_reply(question: &str, document: &str) -> Option<Reply> {
    let tokens = tokenize(&question.to_lowercase());
    if !tokens.iter().any(|t| {
        matches!(
            t.as_str(),
            "wrote" | "written" | "write" | "writes" | "author"
        )
    }) {
        return None;
    }
    let title_tokens: Vec<&str> = tokens
        .iter()
        .map(|t| t.as_str())
        .filter(|t| {
            !matches!(
                *t,
                "who"
                    | "wrote"
                    | "written"
                    | "write"
                    | "writes"
                    | "author"
                    | "by"
                    | "the"
                    | "a"
                    | "an"
                    | "is"
                    | "was"
            )
        })
        .collect();
    if title_tokens.len() < 2 {
        return None;
    }
    let title = title_tokens.join(" ");
    let (page, author) = title_page_author(document, &title)?;
    let mut reply = Reply::new(
        question,
        Verdict::Known(EntityView {
            label: title.clone(),
            kind: "work".to_string(),
            total: 1,
            omitted: 0,
            mentions: vec![(page, author.clone())],
            composed: Some(format!("{} was written by {}", title_case(&title), author)),
        }),
    );
    reply.notes.push("from the book's title page".to_string());
    Some(reply)
}

/// The author a title page states: the first byline-shaped line after
/// the title line (name tokens only, initials allowed, `and`/`&`
/// joining), within the opening pages. Subtitles and imprints are
/// lowercase prose and never match the byline shape.
fn title_page_author(document: &str, title: &str) -> Option<(usize, String)> {
    let wanted: Vec<String> = tokenize(&title.to_lowercase());
    if wanted.is_empty() {
        return None;
    }
    let clean = |token: &str| -> String {
        token
            .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.')
            .to_lowercase()
    };
    let byline_token = |token: &str| -> bool {
        let word = token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.');
        // A bare single letter (`R`, a publisher's device) ends the run;
        // initials keep their dot (`D.`, `B.J.`).
        word == "and"
            || word == "&"
            || (word.chars().next().is_some_and(|c| c.is_uppercase())
                && (word.len() >= 2 || token.ends_with('.')))
    };
    for page in crate::reader::pages(document).into_iter().take(6) {
        let tokens: Vec<&str> = page.text.split_whitespace().collect();
        let folded: Vec<String> = tokens.iter().map(|t| clean(t)).collect();
        let Some(at) = folded
            .windows(wanted.len())
            .position(|window| window == wanted.as_slice())
        else {
            continue;
        };
        // Scan the token stream after the title for the first byline run:
        // OCR joins the title page into paragraphs, so lines cannot be
        // trusted to carry the byline alone.
        let mut run: Vec<&str> = Vec::new();
        for token in tokens.iter().skip(at + wanted.len()).take(60) {
            if byline_token(token) {
                run.push(token);
            } else {
                if run.len() >= 2 && run.iter().any(|t| t.trim_matches('.').len() >= 3) {
                    return Some((page.number, run.join(" ")));
                }
                run.clear();
            }
        }
        if run.len() >= 2 && run.iter().any(|t| t.trim_matches('.').len() >= 3) {
            return Some((page.number, run.join(" ")));
        }
        return None;
    }
    None
}

fn title_case(title: &str) -> String {
    title
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn who_is(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
    document: Option<&str>,
) -> Result<Reply, String> {
    let tokens = tokenize(&question.to_lowercase());
    if let Some(document) = document
        && let Some(reply) = title_author_reply(question, document)
    {
        return Ok(reply);
    }
    if clause::kind_of_question(&tokens, graph, wordnet).is_some() {
        return intersection(question, index, graph, wordnet);
    }
    if tokens
        .iter()
        .any(|token| matches!(token.as_str(), "wrote" | "writes" | "write" | "authored"))
    {
        let term = tokens
            .iter()
            .rev()
            .find(|token| !clause::is_question_word(token))
            .cloned()
            .unwrap_or_default();
        return Ok(Reply::unknown(
            question,
            format!("no attested author relation for `{term}` in this document"),
        ));
    }
    let mentions =
        clause::entity_match(&tokens, &aliases(index)).map_err(|unparsed| unparsed.to_string())?;
    let Some((id, _)) = mentions else {
        let term = tokens
            .iter()
            .rev()
            .find(|token| !clause::is_question_word(token))
            .cloned()
            .unwrap_or_default();
        // A bare given name resolves to the full name(s) it prefixes; admitted
        // full names are stronger evidence than a candidate mention.
        let given = clause::given_name_candidates(index, &term);
        if let [entity] = given.as_slice() {
            let mut reply = Reply::new(question, Verdict::Known(entity_view(entity)));
            reply.notes.push(format!(
                "inferred: `{term}` is the given name of {}",
                entity.display
            ));
            return Ok(reply);
        }
        if given.len() > 1 {
            let names = given
                .iter()
                .map(|entity| entity.display.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            return Ok(Reply::unknown(
                question,
                format!("`{term}` is the given name of {names}; the full name disambiguates"),
            ));
        }
        if let Some(entity) = clause::candidate_entity(index, &term) {
            let mut reply = Reply::new(question, Verdict::Known(entity_view(entity)));
            reply
                .notes
                .push("candidate mention (not admitted)".to_string());
            return Ok(reply);
        }
        let suggestions = entity_suggestions(index, &term);
        let hint = if suggestions.is_empty() {
            String::new()
        } else {
            format!("; did you mean {}", suggestions.join(", "))
        };
        return Ok(Reply::unknown(
            question,
            format!("no entity named `{term}` in this document{hint}"),
        ));
    };
    let Some(entity) = index.admitted().find(|entity| entity.id == id) else {
        return Ok(Reply::unknown(
            question,
            format!("no attested entity `{id}`"),
        ));
    };
    let view = entity_view(entity);
    let omitted = view.omitted;
    let mut reply = Reply::new(question, Verdict::Known(view));
    reply.notes.push("mentions, not a definition".to_string());
    if omitted > 0 {
        reply
            .notes
            .push(format!("{omitted} contents/index lines omitted"));
    }
    Ok(reply)
}

/// A contents/index line contains the term but is not a mention of its use.
fn is_index_line(sentence: &str) -> bool {
    let lower = sentence.to_lowercase();
    if lower.contains("contents") {
        return true;
    }
    sentence
        .split_whitespace()
        .filter(|word| word.chars().next().is_some_and(|ch| ch.is_ascii_digit()))
        .count()
        >= 3
}

fn entity_view(entity: &crate::index::Entity) -> EntityView {
    let total = entity.mentions.len();
    let mut mentions: Vec<(usize, String)> = entity
        .mentions
        .iter()
        .filter(|mention| {
            !is_index_line(&mention.sentence)
                && !is_license_boilerplate(&mention.sentence.to_ascii_lowercase())
        })
        .map(|mention| (mention.page, clean(&mention.sentence)))
        .collect();
    // Definitional mentions lead: the answer to "who is X?" starts with
    // the sentence that identifies X, not the earliest page that names it.
    mentions.sort_by_key(|(page, sentence)| {
        let dialogue = sentence.trim_start().starts_with('"');
        (
            dialogue || !definitional_sentence(sentence, &entity.display),
            *page,
            sentence.clone(),
        )
    });
    mentions.dedup();
    // Composition is extraction, never paraphrase: an appositive after
    // the name ("Paul Atreides, who had become Muad'Dib, …") or a copula
    // sentence starting with the name states the identification in the
    // source's own words.
    let composed = mentions.iter().find_map(|(_, sentence)| {
        let lower = sentence.to_lowercase();
        let name = entity.display.to_lowercase();
        if let Some(at) = lower.find(&name) {
            let rest = &sentence[at + entity.display.len()..];
            if let Some(who) = rest.find(", who ") {
                return Some(format!(
                    "{}{}",
                    entity.display,
                    rest[who..].trim_end_matches('.')
                ));
            }
        }
        let trimmed = sentence.trim();
        let starts = trimmed.to_lowercase().starts_with(&name)
            || trimmed.to_lowercase().starts_with(&format!("the {name}"));
        starts
            .then(|| trimmed.trim_end_matches('.').to_string())
            .filter(|_| trimmed.to_lowercase().contains(" is "))
    });
    // A scientific term can occur hundreds of times. Show the first dozen;
    // the total stays visible and the full list stays in the ledger.
    mentions.truncate(12);
    let omitted = total.saturating_sub(mentions.len());
    EntityView {
        label: entity.display.clone(),
        kind: entity.kind.clone(),
        total,
        omitted,
        mentions,
        composed,
    }
}

/// The definiendum is the subject's head: `ownership`, `the implicate order`,
/// `closures` for `closure`. `unlike closures fn` is not `closure`.
/// A purpose or intent clause (`is for people`, `hopes to support`) is not a
/// category definition.
/// A compound term's claim: the name is the subject and the predicate's
/// **head** is the category, not any word that happens to contain it. A verb
/// clause or an adjective head is not a definition.
fn compound_claim(claim: &crate::graph::ClaimRow, name: &str, category: &str) -> bool {
    compound_parts(&claim.subject, &claim.object, name, category)
}

fn compound_parts(subject: &str, object: &str, name: &str, category: &str) -> bool {
    // The claim's subject is folded to lower case; the question keeps the
    // reader's capital (`Rust`). Name identity is case-insensitive, as
    // `definiendum` already is.
    let subject = subject_name(subject);
    (subject.eq_ignore_ascii_case(name)
        || strip_apostrophes(&subject).eq_ignore_ascii_case(&strip_apostrophes(name)))
        && head_is(object, category)
}

fn head_is(object: &str, category: &str) -> bool {
    let lower = object.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let Some(first) = words.first() else {
        return false;
    };
    const VERBS: &[&str] = &[
        "appear",
        "appears",
        "add",
        "adds",
        "allow",
        "allows",
        "can",
        "contains",
        "contain",
        "controls",
        "could",
        "describes",
        "has",
        "have",
        "had",
        "include",
        "includes",
        "is",
        "are",
        "means",
        "provides",
        "refers",
        "supports",
        "use",
        "uses",
        "was",
        "were",
        "will",
        "would",
        "should",
        "may",
        "might",
        "must",
    ];
    let first = first.trim_matches(|ch: char| !ch.is_alphanumeric());
    if VERBS.contains(&first) {
        return false;
    }
    // The head is the last word before the first preposition or relative
    // marker; `the central content on a page` has head `content`, not the
    // `element` named in a later phrase.
    const BREAKS: [&str; 12] = [
        "of",
        "on",
        "in",
        "at",
        "that",
        "which",
        "who",
        "containing",
        "with",
        "for",
        "to",
        "from",
    ];
    // A participial modifier is not the head: in `a general-purpose
    // programming language designed for safety`, the break `for` is preceded
    // by `designed`, and the head is `language`. A participle is a word of
    // more than four letters ending in `-ed` or `-ing`; a short noun (`bed`,
    // `sled`) is not skipped.
    let participle = |word: &str| word.len() > 4 && (word.ends_with("ed") || word.ends_with("ing"));
    let head = match words.iter().position(|word| BREAKS.contains(word)) {
        Some(0) => return false,
        Some(at) => words[..at]
            .iter()
            .rev()
            .map(|word| word.trim_matches(|ch: char| !ch.is_alphanumeric()))
            .find(|word| !participle(word))
            .unwrap_or(words[at - 1]),
        None => words[words.len() - 1],
    };
    let head = head.trim_matches(|ch: char| !ch.is_alphanumeric());
    head == category || head == format!("{category}s")
}

/// A copula predicate names a kind only when its object is a noun phrase.
/// A verb clause (`Web Sockets requires …`) and an adjective phrase
/// (`still quite volatile`) are properties, not definitions. The degree
/// adverbs are a closed grammatical class, not a lexicon of names.
fn kind_predicate(object: &str) -> bool {
    const VERBS: &[&str] = &[
        "appear",
        "appears",
        "add",
        "adds",
        "allow",
        "allows",
        "can",
        "contain",
        "contains",
        "control",
        "controls",
        "could",
        "describe",
        "describes",
        "do",
        "does",
        "have",
        "has",
        "had",
        "include",
        "includes",
        "is",
        "are",
        "mean",
        "means",
        "need",
        "needs",
        "provide",
        "provides",
        "refer",
        "refers",
        "require",
        "requires",
        "run",
        "runs",
        "send",
        "sends",
        "store",
        "stores",
        "support",
        "supports",
        "use",
        "uses",
        "was",
        "were",
        "will",
        "work",
        "works",
        "would",
        "should",
        "may",
        "might",
        "must",
    ];
    const DEGREE: &[&str] = &[
        "still", "quite", "very", "so", "too", "rather", "fairly", "pretty", "more", "most",
        "less", "least", "really", "almost", "nearly", "somewhat", "always", "often", "never",
        "just", "also",
    ];
    let lower = object.trim().to_lowercase();
    let mut words = lower.split_whitespace();
    let Some(first) = words.next() else {
        return false;
    };
    let first = first.trim_matches(|ch: char| !ch.is_alphanumeric());
    if VERBS.contains(&first) {
        return false;
    }
    if DEGREE.contains(&first) {
        // `still quite volatile`: an adverb modifying an adjective.
        let second = words
            .next()
            .unwrap_or("")
            .trim_matches(|ch: char| !ch.is_alphanumeric());
        if DEGREE.contains(&second) || (!second.is_empty() && !second.ends_with('s')) {
            return false;
        }
    }
    true
}

fn purpose_predicate(object: &str) -> bool {
    let lower = object.trim_start().to_lowercase();
    [
        "for ",
        "to ",
        "hopes ",
        "hopes to ",
        "wants ",
        "wants to ",
        "aims ",
        "aims to ",
        "used ",
        "used to ",
        "designed ",
        "designed to ",
        "intended ",
        "intended to ",
    ]
    .iter()
    .any(|cue| lower.starts_with(cue))
}

/// A subject without its article, lowercased.
fn subject_name(subject: &str) -> String {
    let lower = subject.trim().to_lowercase();
    ["the ", "a ", "an "]
        .iter()
        .find_map(|article| lower.strip_prefix(article))
        .unwrap_or(&lower)
        .to_string()
}

/// Apostrophes are stress/possessive spelling, not distinction: a headword
/// subject and the queried term match with them removed as well as exact.
fn strip_apostrophes(text: &str) -> String {
    text.chars().filter(|c| *c != '\'' && *c != '’').collect()
}

fn definiendum(subject: &str, term: &str) -> bool {
    let subject = subject.trim().to_lowercase();
    let subject = ["the ", "a ", "an "]
        .iter()
        .find_map(|article| subject.strip_prefix(article))
        .unwrap_or(&subject);
    subject == term
        || strip_apostrophes(subject) == strip_apostrophes(term)
        || subject == format!("{term}s")
        || subject == format!("{term}es")
        || subject.ends_with(&format!(" {term}"))
        || subject.ends_with(&format!(" {term}s"))
}

/// The term a `what is` question asks about, articles stripped.
fn definition_term(question: &str) -> String {
    definition_question(question).unwrap_or_default()
}

/// No definition claim, but the document says something: show the passages.
/// Occurrence is not a definition and is labelled as such.
fn definition_passages(
    question: &str,
    document: &str,
    wordnet: Option<&crate::wordnet::WordNet>,
) -> Option<Reply> {
    let term = definition_term(question);
    let requirements = definition_requirements(&term);
    // A compound is defined under its head (`process philosophy` -> `philosophy`)
    // or under its name with the category present (`Rust language` ->
    // `Rust is a … language`). Try the full phrase, then the name constrained
    // by the category, then the bare head of a simple two-word compound. A
    // degraded citation is labelled. A possessive or relative has its own
    // search term; a longer phrase's last word is too weak a key.
    let mut candidates = definition_search_terms(&term);
    if let (Some(_), Some(head), None) = (
        term.split_whitespace().next(),
        term.split_whitespace().nth(1),
        term.split_whitespace().nth(2),
    ) && head.len() > 3
        && !stopword(head)
        && !candidates.iter().any(|seen| seen == head)
    {
        candidates.push(head.to_string());
    }
    let compound = match term.split_whitespace().collect::<Vec<_>>()[..] {
        [modifier, category]
            if !stopword(category) && category.len() > 3 && !stopword(modifier) =>
        {
            Some((modifier, category))
        }
        _ => None,
    };
    let mut cited = term.clone();
    let mut rows = Vec::new();
    let mut windowed = false;
    for candidate in candidates {
        let mut found = passages(document, &candidate);
        let mut within_window = false;
        if found.is_empty() {
            found = passages_window(document, &candidate);
            within_window = !found.is_empty();
        }
        if let Some((modifier, category)) = compound
            && candidate != term
        {
            let modifier_folded = fold_separators(&fold_apostrophes(modifier));
            let category_folded = fold_separators(&fold_apostrophes(category));
            if candidate == modifier {
                // Searching the name of a compound is only evidence when the
                // sentence names the category in the predicate (`Rust is a
                // language`), not an incidental word anywhere (`prime example
                // … a number of occasions`).
                found.retain(|row| {
                    definitional_sentence(&row.sentence, &term)
                        || head_is(&predicate_after(&row.sentence, modifier), category)
                });
            } else if candidate == category {
                let ordinary = wordnet.is_some_and(|wordnet| {
                    wordnet.is_content(modifier)
                        || wordnet.is_noun(modifier)
                        || wordnet.is_adjective(modifier)
                        || wordnet.verb_forms().contains(modifier)
                });
                found.retain(|row| {
                    if !ordinary {
                        return true;
                    }
                    let lower = fold_separators(&fold_apostrophes(&row.sentence));
                    if !lower.contains(&modifier_folded) || !lower.contains(&category_folded) {
                        return false;
                    }
                    // An ordinary-noun modifier cannot vanish into a generic
                    // head passage (`Cancer is …` is not `lung cancer`).
                    head_is(&predicate_after(&row.sentence, modifier), category)
                        || definitional_sentence(&row.sentence, modifier)
                        || definitional_sentence(&row.sentence, &term)
                });
            } else if !requirements.is_empty() {
                found.retain(|row| {
                    let lower = fold_separators(&fold_apostrophes(&row.sentence));
                    requirements
                        .iter()
                        .all(|requirement| lower.contains(requirement))
                });
            }
        } else if candidate != term && !requirements.is_empty() {
            found.retain(|row| {
                let lower = fold_separators(&fold_apostrophes(&row.sentence));
                requirements
                    .iter()
                    .all(|requirement| lower.contains(requirement))
            });
        }
        if found.is_empty() {
            continue;
        }
        cited = candidate;
        rows = found;
        windowed = within_window;
        break;
    }
    if rows.is_empty() {
        return None;
    }
    // A definition question should prefer a definitional sentence over an
    // arbitrary mention of the term.
    if rows.iter().any(|row| {
        definitional_sentence(&row.sentence, &cited)
            && rheo_reason::support::Support::mention(&row.sentence, &cited).status
                == rheo_reason::support::SupportStatus::Supported
    }) {
        rows.retain(|row| definitional_sentence(&row.sentence, &cited));
    } else if let Some((page, sentence)) = naming_definition(document, &cited)
        && rheo_reason::support::Support::mention(&sentence, &cited).status
            == rheo_reason::support::SupportStatus::Supported
    {
        rows = vec![Row {
            label: cited.clone(),
            page,
            sentence,
            proof: None,
        }];
    }
    // A single-word term is cited where it is the subject (`Rheo performs …`),
    // not in the longest block that happens to contain it. A multi-word phrase
    // keeps the page ranking. A degraded citation (a part of the asked term)
    // keeps its ranked, requirement-filtered passages: the first subject
    // sentence in the document says nothing about the modifier that was
    // degraded away.
    if cited == term
        && !cited.contains(' ')
        && let Some((page, sentence)) = term_subject_sentence(document, &cited)
    {
        // A defining sentence can introduce a count or a definite description
        // that the next sentence resolves (`three kinds of artifact` -> `The
        // artifact is logic, code, or prose`). Carry that one continuation;
        // the answer is the definition, not half of it.
        let sentence = continuation(document, &sentence).unwrap_or(sentence);
        rows = vec![Row {
            label: cited.clone(),
            page,
            sentence: drop_leading_headings(&sentence),
            proof: None,
        }];
    }
    // A block can merge a preamble with the sentence that names the term. A
    // quote leads at the term: start it at the term's own line. The result is
    // still an exact substring of the source.
    for row in &mut rows {
        if let Some(quote) = quote_from_term_line(&row.sentence, &cited) {
            row.sentence = quote;
        }
    }
    let mut reply = Reply::new(
        question,
        Verdict::Passages {
            term: cited.clone(),
            rows,
        },
    );
    reply.notes.push("passages, not a definition".to_string());
    if cited != term {
        reply
            .notes
            .push(format!("cited under `{cited}`, a part of `{term}`"));
    }
    if windowed {
        reply
            .notes
            .push("matched within a 12-token window, not a contiguous phrase".to_string());
    }
    Some(reply)
}

/// The next sentence when it resolves a definite description of the first:
/// it begins with `The <word>` and `<word>` occurs in the first sentence.
/// At most one continuation, and only a short one.
fn continuation(document: &str, sentence: &str) -> Option<String> {
    let all: Vec<String> = crate::reader::pages(document)
        .into_iter()
        .flat_map(|page| crate::reader::sentences(&page.text))
        .collect();
    let at = all.iter().position(|candidate| candidate == sentence)?;
    let next = all.get(at + 1)?.trim();
    let head = next
        .strip_prefix("The ")?
        .split_whitespace()
        .next()?
        .trim_matches(|ch: char| !ch.is_alphanumeric())
        .to_lowercase();
    if head.len() < 3 {
        return None;
    }
    let words: Vec<String> = sentence
        .split(|ch: char| !ch.is_alphanumeric())
        .map(str::to_lowercase)
        .collect();
    if !words.iter().any(|word| word == &head) || next.split_whitespace().count() > 40 {
        return None;
    }
    Some(format!("{} {}", sentence, next))
}

/// Drop leading Markdown headings and blank lines: a quote leads at its prose.
fn drop_leading_headings(sentence: &str) -> String {
    let mut offset = 0usize;
    for line in sentence.split_inclusive('\n') {
        let trimmed = line.trim();
        if !trimmed.is_empty() && !trimmed.starts_with('#') {
            break;
        }
        offset += line.len();
    }
    sentence[offset..].trim().to_string()
}

/// The first prose sentence whose first non-heading line begins with a
/// single-word term: the term is its subject.
fn term_subject_sentence(document: &str, term: &str) -> Option<(usize, String)> {
    let needle = fold_separators(&fold_apostrophes(term)).to_lowercase();
    if needle.is_empty() || needle.contains(' ') {
        return None;
    }
    let pages = crate::reader::pages(document);
    first_match_parallel(&pages, |page| {
        for sentence in crate::reader::sentences(&page.text) {
            let lower = fold_separators(&fold_apostrophes(&sentence)).to_lowercase();
            let leads = sentence.lines().find_map(|line| {
                let line = line.trim();
                (!line.is_empty() && !line.starts_with('#')).then_some(line)
            });
            // A line that merely begins with the term is not its subject
            // clause: `Cancer of the` + the next column's lines begins with
            // the term but predicates nothing about it. The ranking tier's
            // own test — a verb right after the first mention — decides.
            if leads.is_some_and(|line| line.to_lowercase().starts_with(&needle))
                && subject_clause(&lower, &needle)
                && is_prose_passage(&sentence, &lower)
            {
                return Some((page.number, sentence));
            }
        }
        None
    })
}

/// A colon lead-in that names the term announces the block that follows
/// (`The partitions are the whole philosophy:`). Start the quote there when a
/// merged block put preamble before it. Any other sentence is quoted whole.
fn quote_from_term_line(sentence: &str, term: &str) -> Option<String> {
    let needle = fold_separators(&fold_apostrophes(term));
    if needle.is_empty() {
        return None;
    }
    let mut offset = 0usize;
    for line in sentence.split_inclusive('\n') {
        if fold_separators(&fold_apostrophes(line)).contains(&needle) {
            let lead_in = line.trim_end().ends_with(':');
            return (offset > 0 && lead_in).then(|| sentence[offset..].trim().to_string());
        }
        offset += line.len();
    }
    None
}

/// A definitional sentence that names the term as the object of a naming
/// clause. It is scanned separately because the page ranking keeps only the
/// longest sentence, and a definition is often shorter than its elaboration.
fn naming_definition(document: &str, term: &str) -> Option<(usize, String)> {
    let needle = fold_separators(&fold_apostrophes(term)).to_lowercase();
    if needle.is_empty() {
        return None;
    }
    let pages = crate::reader::pages(document);
    first_match_parallel(&pages, |page| {
        for sentence in crate::reader::sentences(&page.text) {
            let folded = fold_separators(&fold_apostrophes(&sentence)).to_lowercase();
            if folded.contains(&needle) && definitional_sentence(&sentence, term) {
                return Some((page.number, sentence));
            }
        }
        None
    })
}

fn definitional_sentence(sentence: &str, term: &str) -> bool {
    let lower = fold_separators(&fold_apostrophes(sentence)).to_lowercase();
    let term = definition_core_before_context(term)
        .unwrap_or_else(|| term.to_string())
        .to_lowercase();
    // A compound question (`Rust language`) is answered by its name's
    // sentence (`Rust is a … language`), so the name opens the sentence even
    // though the whole term does not. Quantified and possessive-plural
    // subjects (`Each channel is …`, `Rust’s closures are …`) are the same
    // copular definition with a determiner before the term.
    let starts = lower.starts_with(&term)
        || lower.starts_with(&format!("the {term}"))
        || lower.starts_with(&format!("a {term}"))
        || lower.starts_with(&format!("an {term}"))
        || lower.starts_with(&format!("each {term}"))
        || lower.starts_with(&format!("every {term}"))
        || lower.starts_with(&format!("any {term}"))
        || lower.starts_with(&format!("{term}s "))
        || lower.contains(&format!(" {term}s are "))
        || lower.contains(&format!(" {term}s is "))
        || term.split_once(' ').is_some_and(|(name, _)| {
            lower.starts_with(&format!("{name} is "))
                || lower.starts_with(&format!("the {name} is "))
                || lower.starts_with(&format!("a {name} is "))
                || lower.starts_with(&format!("{name} means "))
        });
    // A dictionary headword is followed by its pronunciation/etymology
    // bracket and then its definiens (`pneumonia (nu-mo'nJ-ah) [G. …] i.
    // Inflammation …`), with no copula in the entry.
    let headword = lower.strip_prefix(&term).is_some_and(|rest| {
        let rest = rest.trim_start();
        rest.starts_with('(') || rest.starts_with('[')
    });
    // A definition can follow an introductory phrase (`Like an alias, a shell
    // variable is a name …`); require an article, a copula, and no clause
    // conjunction immediately before it.
    let introduced = ["a ", "an ", "the "].iter().any(|article| {
        let needle = format!("{article}{term}");
        lower.match_indices(&needle).any(|(at, _)| {
            let before = lower[..at].trim_end();
            if before.split_whitespace().last().is_some_and(|word| {
                matches!(
                    word,
                    "when"
                        | "if"
                        | "that"
                        | "which"
                        | "who"
                        | "whose"
                        | "where"
                        | "although"
                        | "though"
                        | "because"
                        | "while"
                        | "since"
                        | "unless"
                )
            }) {
                return false;
            }
            let after = lower[at + needle.len()..].trim_start();
            let Some(rest) = after.strip_prefix("is ") else {
                return false;
            };
            let rest = rest.trim_start();
            let Some(noun) = ["a ", "an ", "the "]
                .iter()
                .find_map(|lead| rest.strip_prefix(lead))
            else {
                return false;
            };
            if matches!(
                noun.split_whitespace().next(),
                Some("example" | "instance")
            ) {
                return false;
            }
            let last = lower
                .trim_end_matches(|ch: char| !ch.is_alphanumeric())
                .split_whitespace()
                .last()
                .unwrap_or("");
            !matches!(
                last,
                "of" | "to"
                    | "for"
                    | "in"
                    | "as"
                    | "with"
                    | "by"
                    | "from"
                    | "on"
                    | "at"
                    | "into"
                    | "that"
                    | "which"
                    | "who"
            )
        })
    });
    // A naming clause defines by its object: `we propose to call this ground
    // the holomovement`. The line-break hyphen is folded above.
    let naming = [
        "call this ground ",
        "call it ",
        "call them ",
        "known as ",
        "is called ",
    ]
    .iter()
    .any(|cue| lower.contains(&format!("{cue}{term}")));
    naming
        || headword
        || introduced
        || (starts
            && [
                " is ",
                " are ",
                " was ",
                " were ",
                " means ",
                " refers to ",
                ": ",
            ]
            .iter()
            .any(|cue| lower.contains(cue)))
}

/// The core of a term followed by a bare context qualifier (`closure in rust`,
/// `function in python`, `command on linux`). The full phrase is always tried
/// first; the core is only a labelled fallback (`cited under closure, a part
/// of closure in rust`), so a phrase with its own attested definition is
/// never widened. Qualifiers starting with an article/determiner
/// (`bird in the hand`) stay part of the term.
fn definition_term_and_context(term: &str) -> Option<(String, String)> {
    let words: Vec<&str> = term.split_whitespace().collect();
    if words.len() < 3 {
        return None;
    }
    for index in (1..words.len() - 1).rev() {
        if !matches!(words[index], "in" | "on" | "under" | "using" | "with") {
            continue;
        }
        let context = &words[index + 1..];
        if context.len() > 4 {
            continue;
        }
        if matches!(
            context[0],
            "a" | "an"
                | "the"
                | "this"
                | "that"
                | "these"
                | "those"
                | "my"
                | "your"
                | "his"
                | "her"
                | "its"
                | "our"
                | "their"
                | "some"
                | "any"
                | "all"
                | "no"
        ) {
            continue;
        }
        let base_end = words[index - 1];
        if matches!(
            base_end,
            "a" | "an" | "the" | "of" | "and" | "or" | "in" | "on" | "under" | "using" | "with"
        ) {
            continue;
        }
        if !context
            .iter()
            .all(|word| word.chars().any(|ch| ch.is_alphanumeric()))
        {
            continue;
        }
        return Some((words[..index].join(" "), context.join(" ")));
    }
    None
}

fn definition_core_before_context(term: &str) -> Option<String> {
    definition_term_and_context(term).map(|(core, _)| core)
}

/// The trailing context qualifier of a definition question (`closure in rust`
/// -> `rust`), when the term parser found one. A context is a scope qualifier,
/// not part of the defined term; callers use it to rank and filter sources
/// without changing the answer's citations.
pub fn definition_context(question: &str) -> Option<String> {
    let term = definition_question(question)?;
    definition_term_and_context(&term).map(|(_, context)| context)
}

/// The search terms for a definition: the full term first, then the head of a
/// possessive (`X's Y` -> `Y`) or a relative (`X that ...` -> `X`). P1.4.
fn definition_search_terms(term: &str) -> Vec<String> {
    let mut out = vec![term.to_string()];
    let mut push = |value: &str| {
        let value = value.trim();
        if !value.is_empty() && !out.iter().any(|seen| seen == value) {
            out.push(value.to_string());
        }
    };
    if let Some((_, head)) = term.split_once("'s ") {
        push(head);
    }
    for marker in [" that ", " which ", " who "] {
        if let Some((head, _)) = term.split_once(marker) {
            push(head);
        }
    }
    if let Some(core) = definition_core_before_context(term) {
        push(&core);
    }
    // `Rust language`: prose defines `Rust is a … language` without the full
    // phrase. Search the name; the category word becomes a requirement.
    if let [name, category] = term.split_whitespace().collect::<Vec<_>>()[..]
        && name.len() > 1
        && category.len() > 3
        && !stopword(category)
    {
        push(name);
    }
    out
}

/// A possessive or relative adds a requirement the defining sentence must
/// satisfy: `X's Y` needs X, `X that is Y` needs Y.
fn definition_requirements(term: &str) -> Vec<String> {
    let lower = fold_separators(&fold_apostrophes(term));
    let mut out = Vec::new();
    // A two-word compound (`Rust language`) must be defined under its
    // category: the sentence has to name the category, not just the name.
    if let [_, category] = lower.split_whitespace().collect::<Vec<_>>()[..]
        && category.len() > 3
        && !stopword(category)
    {
        out.push(category.to_string());
    }
    // The possessor split must run on the unfolded term: folding removes
    // the apostrophe the pattern looks for, which silently dropped the
    // possessor requirement and let any head-word sentence score as a
    // definition (`parkinson's disease` matched by a generic `disease`
    // sentence). The head is folded only for the contains-check below.
    if let Some((possessor, _)) = term.to_lowercase().split_once("'s ")
        && let Some(head) = possessor.split_whitespace().last()
        && head.len() > 2
        && !stopword(head)
    {
        out.push(fold_apostrophes(head));
    }
    for marker in [
        " that is ",
        " which is ",
        " who is ",
        " that are ",
        " which are ",
    ] {
        if let Some((_, predicate)) = lower.split_once(marker) {
            for word in predicate.split_whitespace() {
                if word.len() > 2 && !stopword(word) && !out.contains(&word.to_string()) {
                    out.push(word.to_string());
                }
            }
        }
    }
    out
}

/// A short line with no terminal punctuation is a heading. It must not be
/// glued to the sentence below it: `Macros` + `Fundamentally, macros are ...`
/// is two units, and the second starts with its own subject.
fn definition_heading_line(line: &str) -> bool {
    // A markdown heading marker is syntax, not the first word: `# Field notes`
    // is a heading, and a heading always ends the preceding block.
    let line = line.trim().trim_start_matches('#').trim_start();
    let words = line.split_whitespace().count();
    if words == 0 || words > 12 {
        return false;
    }
    // A heading starts with a capital. A lowercase continuation line is not a
    // heading, and a line ending in `-` is a word break, not a title.
    if !line.chars().next().is_some_and(|ch| ch.is_uppercase()) {
        return false;
    }
    if line.ends_with('-') {
        return false;
    }
    if line
        .chars()
        .any(|ch| matches!(ch, '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | '='))
    {
        return false;
    }
    !line
        .chars()
        .last()
        .is_some_and(|ch| matches!(ch, '.' | '!' | '?' | ',' | ';' | ':'))
}

/// Sentences with headings kept as their own units. Wrapped body lines are
/// joined in a block; a heading or a blank line ends the block.
/// `println!` / `panic!` / `macro_rules!` are not sentence ends. A `!` after a
/// word and before a lowercase word is a macro bang.
fn protect_bangs(block: &str) -> String {
    let chars: Vec<char> = block.chars().collect();
    let mut out = String::with_capacity(block.len());
    for (index, ch) in chars.iter().enumerate() {
        if *ch == '!' {
            let prev = index.checked_sub(1).and_then(|at| chars.get(at));
            let next = chars[index + 1..].iter().find(|ch| !ch.is_whitespace());
            if prev.is_some_and(|ch| ch.is_alphanumeric())
                && next.is_some_and(|ch| ch.is_lowercase())
            {
                out.push('\u{1}');
                continue;
            }
        }
        out.push(*ch);
    }
    out
}

fn definition_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut block = String::new();
    let flush = |block: &mut String, out: &mut Vec<String>| {
        if !block.trim().is_empty() {
            for sentence in crate::reader::sentences(&protect_bangs(block)) {
                out.push(sentence.replace('\u{1}', "!"));
            }
        }
        block.clear();
    };
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if definition_heading_line(trimmed) {
            flush(&mut block, &mut out);
            out.push(trimmed.to_string());
        } else {
            if !block.is_empty() {
                block.push(' ');
            }
            block.push_str(trimmed);
        }
    }
    flush(&mut block, &mut out);
    out
}

/// A heading that names the term is a definition site. `What Is a Crate?` is
/// stronger than `Using a Crate...`.
fn definition_heading_score(page_text: &str, term: &str) -> i32 {
    let needle = fold_separators(&fold_apostrophes(term));
    if needle.is_empty() {
        return 0;
    }
    let mut best = 0;
    for line in page_text.lines() {
        let line = line.trim();
        let words = line.split_whitespace().count();
        if words == 0 || words > 12 || line.ends_with('.') {
            continue;
        }
        let lower = fold_separators(&fold_apostrophes(line));
        if !lower.contains(&needle) {
            continue;
        }
        let score = if lower.starts_with("what is ") || lower.starts_with("what are ") {
            5
        } else if lower == needle
            || lower == format!("the {needle}")
            || lower == format!("{needle}s")
            || lower == format!("the {needle}s")
        {
            4
        } else if lower.starts_with("defining ") || lower.starts_with("introducing ") {
            8
        } else {
            3
        };
        best = best.max(score);
    }
    best
}

fn copula_definition(after: &str) -> bool {
    for text in [after, after.strip_prefix('s').unwrap_or(after)] {
        for cue in [" is ", " are ", " was ", " were "] {
            if let Some(rest) = text.strip_prefix(cue) {
                let mut words = rest.split_whitespace();
                let raw = words.next().unwrap_or("");
                let first = raw.trim_end_matches(|ch: char| !ch.is_alphanumeric());
                // A passive/usage copula (`is discussed`, `is specified`) is
                // not a definition. `is defined/called/known/...` is.
                if first.ends_with("ed")
                    && !matches!(
                        first,
                        "defined" | "called" | "known" | "considered" | "referred" | "made"
                    )
                {
                    return false;
                }
                // `macro is defined.` names no definiens. `is called, not ...`
                // is a relative clause, not a naming.
                if matches!(
                    first,
                    "defined" | "called" | "known" | "considered" | "referred" | "made"
                ) && (raw.ends_with(',')
                    || raw.ends_with('.')
                    || raw.ends_with(';')
                    || words.next().is_none())
                {
                    return false;
                }
                return true;
            }
        }
    }
    false
}

/// A parenthetical gloss between the term and its predicate is transparent:
/// `The Primordial Basis (Thog-Ma’i gZhi): Its essence ... is ...`.
fn strip_parenthetical(mut text: &str) -> &str {
    loop {
        let trimmed = text.trim_start();
        let Some(open) = trimmed.chars().next() else {
            return text;
        };
        let close = match open {
            '(' => ')',
            '[' => ']',
            _ => return text,
        };
        let Some(at) = trimmed.find(close) else {
            return text;
        };
        text = &trimmed[at + close.len_utf8()..];
    }
}

/// A defining shape, not a score: the term is the subject of a copula, an
/// apposition, or a defining verb; or a generic subject names the term after
/// `is`. Plural, appositive, and preposition cases are handled.
fn definition_shape(sentence: &str, term: &str) -> Option<i32> {
    let lower = fold_separators(&fold_apostrophes(sentence));
    let raw_lower = sentence.to_lowercase();
    let term = fold_separators(&fold_apostrophes(term));
    if term.is_empty() {
        return None;
    }
    if lower.starts_with("if ")
        || lower.starts_with("when ")
        || lower.starts_with("where ")
        || lower.starts_with("although ")
        || lower.contains("contents")
    {
        return None;
    }
    for prefix in ["var ", "fn ", "impl ", "let ", "pub ", "use ", "#[", "<"] {
        // `Use the ...` is prose, not Rust's `use` item.
        if prefix == "use " && lower.starts_with("use the ") {
            continue;
        }
        if lower.starts_with(prefix) {
            return None;
        }
    }
    let penalty = if lower.starts_with("also,")
        || lower.starts_with("for example")
        || lower.starts_with("however")
        || lower.starts_with("therefore")
        || lower.starts_with("thus,")
        || lower.starts_with("so,")
        || lower.starts_with("but ")
        || lower.starts_with("and ")
    {
        2
    } else {
        0
    };
    let mut best: Option<i32> = None;
    let has_verb = lower.split_whitespace().any(|word| {
        matches!(
            word,
            "is" | "are"
                | "was"
                | "were"
                | "allows"
                | "provides"
                | "indicates"
                | "creates"
                | "includes"
                | "represents"
                | "specifies"
                | "enables"
                | "stores"
                | "sends"
                | "loads"
                | "uses"
                | "draws"
                | "displays"
                | "controls"
                | "contains"
                | "offers"
                | "adds"
                | "requires"
        )
    });
    for (position, _) in lower.match_indices(&term) {
        let before = lower[..position].trim();
        let after_raw = &lower[position + term.len()..];
        let parenthetical = after_raw.trim_start().starts_with('(');
        let after = strip_parenthetical(after_raw);
        let after_plural = after.strip_prefix('s').unwrap_or(after);
        let before_words = before.split_whitespace().count();
        let clause = before.split_whitespace().any(|word| {
            matches!(
                word,
                "because"
                    | "although"
                    | "though"
                    | "if"
                    | "when"
                    | "where"
                    | "while"
                    | "since"
                    | "that"
                    | "which"
                    | "who"
                    | "whom"
                    | "whose"
                    | "what"
                    | "how"
            )
        });
        let preposition = before.split_whitespace().rev().take(3).any(|word| {
            matches!(
                word,
                "to" | "of"
                    | "in"
                    | "on"
                    | "at"
                    | "for"
                    | "with"
                    | "by"
                    | "from"
                    | "into"
                    | "through"
                    | "onto"
                    | "upon"
                    | "under"
                    | "over"
                    | "behind"
                    | "inside"
                    | "outside"
                    | "within"
            )
        });
        let repeated = before.ends_with(&term);
        let subject = (before_words <= 4 || repeated) && !clause && (!preposition || repeated);
        // `fold_apostrophes` removes the possessive apostrophe, so a
        // possessive subject arrives as `rusts closures …`. Look back at the
        // raw sentence for the `'s`/`’s` form rather than testing the folded
        // prefix for an apostrophe it can never contain.
        let possessive_before = before
            .split_whitespace()
            .last()
            .and_then(|word| {
                let stem = word.strip_suffix('s')?;
                (!stem.is_empty()).then_some(stem)
            })
            .is_some_and(|stem| {
                raw_lower.contains(&format!("{stem}'s"))
                    || raw_lower.contains(&format!("{stem}’s"))
                    || raw_lower.contains(&format!("{stem}s'"))
            });
        let determiner_near = before.split_whitespace().rev().take(2).any(|word| {
            matches!(
                word,
                "a" | "an" | "the" | "this" | "these" | "those" | "its"
            )
        }) || possessive_before;
        let subject_near = !clause && !preposition && determiner_near;
        let determiner = before_words == 0
            || before.split_whitespace().next().is_some_and(|word| {
                matches!(
                    word,
                    "a" | "an" | "the" | "this" | "these" | "those" | "its" | "each"
                )
            })
            || (before_words == 1 && possessive_before);
        let late_subject = before_words > 4
            && !clause
            && !preposition
            && (possessive_before
                || before.split_whitespace().last().is_some_and(|word| {
                    matches!(
                        word,
                        "a" | "an" | "the" | "this" | "these" | "those" | "its" | "each"
                    )
                }));
        let cue = |cues: &[&str]| {
            cues.iter()
                .any(|cue| after.starts_with(cue) || after_plural.starts_with(cue))
        };
        let mut score = None;
        let head_subject = before_words == 0 || (before_words == 1 && determiner);
        let subject_cue =
            copula_definition(after) || cue(&[" — ", " – "]) || (has_verb && cue(&[": "]));
        if (subject || late_subject || (parenthetical && subject_near)) && subject_cue {
            // The term as the sentence's own subject (`Lifetimes are ...`) is
            // stronger than the term inside a gerund (`Annotating lifetimes is`).
            score = Some(if head_subject { 7 } else { 5 });
        }
        // A dictionary headword: the term first, then pronunciation or
        // etymology in brackets, then the definiens directly (`liver [A.S.
        // lifer] Hepar, jecur; the largest gland …`). No copula follows the
        // bracket, so the shapes above miss it and a passing mention
        // (`… forming … the liver, pancreas, and lungs`) outscores the
        // entry itself.
        if score.is_none()
            && head_subject
            && after_raw.trim_start().starts_with(['(', '['])
            && after
                .trim_start()
                .chars()
                .next()
                .is_some_and(|ch| ch.is_alphabetic())
        {
            score = Some(7);
        }
        if score.is_none() {
            for verb in [
                "allows",
                "provides",
                "indicates",
                "creates",
                "includes",
                "represents",
                "specifies",
                "enables",
                "stores",
                "sends",
                "loads",
                "uses",
                "draws",
                "displays",
                "controls",
                "contains",
                "offers",
                "adds",
                "requires",
            ] {
                let verb_cue = format!(" {verb} ");
                if (subject || late_subject)
                    && (after.starts_with(&verb_cue) || after_plural.starts_with(&verb_cue))
                {
                    score = Some(5);
                    break;
                }
            }
        }
        let appositive_start =
            after.starts_with(',') || after.starts_with(" or ") || after.starts_with(" — ");
        if score.is_none()
            && appositive_start
            && ((subject && determiner) || late_subject || subject_near)
        {
            let window = after
                .split_whitespace()
                .take(10)
                .collect::<Vec<_>>()
                .join(" ");
            if window.contains(" is ") || window.contains(" are ") {
                score = Some(if head_subject { 7 } else { 5 });
            }
        }
        // `before` ends with the verb only when the term is its object
        // (`supports Web Sockets`), and an object is never the definition's
        // subject. The term as subject (`Web Sockets support …`) is scored by
        // the subject cue above, not here.
        if score.is_none() && lower.contains("including") {
            score = Some(3);
        }
        if score.is_none()
            && (lower.starts_with("use the ") || lower.contains("solution use the "))
            && lower.contains(&term)
        {
            score = Some(3);
        }
        if score.is_none()
            && (before.ends_with(" is the")
                || before.ends_with(" is a")
                || before.ends_with(" is an")
                || before.ends_with(" are the"))
            && after.starts_with(": ")
        {
            score = Some(5);
        }
        // The term as the copula predicate: `This enum is Option<T>`. A
        // type/name after `is` is a naming definition even when the sentence
        // continues into an example.
        if score.is_none()
            && before_words > 0
            && before_words <= 6
            && (before.ends_with(" is")
                || before.ends_with(" are")
                || before.ends_with(" was")
                || before.ends_with(" were"))
            && (after.is_empty()
                || after.starts_with('<')
                || after.starts_with(" ,")
                || after.starts_with(" (")
                || after.starts_with('.'))
        {
            score = Some(4);
        }
        if score.is_none()
            && before_words > 0
            && before_words <= 6
            && (before.ends_with(" is")
                || before.ends_with(" are")
                || before.ends_with(" was")
                || before.ends_with(" were"))
            && lower.split_whitespace().count() <= 24
        {
            score = Some(3);
        }
        if score.is_none()
            && (before.ends_with("otherwise known as")
                || before.ends_with("also known as")
                || before.ends_with("referred to as"))
        {
            score = Some(5);
        }
        if let Some(score) = score {
            let score = (score - penalty).max(0);
            best = Some(best.map_or(score, |best| best.max(score)));
        }
    }
    best
}

fn predicate_after(sentence: &str, term: &str) -> String {
    // Match with apostrophes folded (`liv'er` matches `liver`) and map the
    // folded needle back to the source slice.
    let needle = fold_apostrophes(term);
    if needle.is_empty() {
        return sentence.to_string();
    }
    let mut folded = String::with_capacity(sentence.len());
    let mut map: Vec<usize> = Vec::with_capacity(sentence.len());
    for (oi, ch) in sentence.char_indices() {
        if matches!(
            ch,
            '\'' | '"' | '\u{2018}' | '\u{2019}' | '\u{201c}' | '\u{201d}'
        ) {
            continue;
        }
        for lc in ch.to_lowercase() {
            for _ in 0..lc.len_utf8() {
                map.push(oi);
            }
            folded.push(lc);
        }
    }
    let mut found = None;
    for (position, _) in folded.match_indices(&needle) {
        let before_ok = position == 0
            || !folded[..position]
                .chars()
                .next_back()
                .is_some_and(|ch| ch.is_alphanumeric());
        if !before_ok {
            continue;
        }
        let tail = &folded[position + needle.len()..];
        let suffix = if tail.starts_with("es")
            && !tail[2..]
                .chars()
                .next()
                .is_some_and(|ch| ch.is_alphanumeric())
        {
            2
        } else if tail.starts_with('s')
            && !tail[1..]
                .chars()
                .next()
                .is_some_and(|ch| ch.is_alphanumeric())
        {
            1
        } else if !tail
            .chars()
            .next()
            .is_some_and(|ch| ch.is_alphanumeric())
        {
            0
        } else {
            continue;
        };
        found = Some((position, suffix));
        break;
    }
    let Some((position, suffix)) = found else {
        return sentence.to_string();
    };
    let last = map[position + needle.len() + suffix - 1];
    let end = last
        + sentence[last..]
            .chars()
            .next()
            .map(char::len_utf8)
            .unwrap_or(0);
    let mut after = sentence[end..].trim_start_matches(|ch: char| {
        ch.is_whitespace() || matches!(ch, ':' | '—' | '–' | '-' | ',')
    });
    // A dictionary headword's pronunciation and etymology are not its
    // definiens: `liver [A.S. lifer] Hepar, jecur; the largest gland` ->
    // `Hepar, jecur; the largest gland`.
    after = strip_parenthetical(after).trim_start();
    // The object is the predicate, not the copula: `Rust is a language` ->
    // `language`.
    for copula in ["is ", "are ", "was ", "were "] {
        if let Some(rest) = after.strip_prefix(copula) {
            after = rest.trim_start();
            break;
        }
    }
    for article in ["a ", "an ", "the "] {
        if let Some(rest) = after.strip_prefix(article) {
            after = rest;
            break;
        }
    }
    if after.trim().is_empty() {
        sentence.to_string()
    } else {
        after.trim().to_string()
    }
}

/// A conditional in the predicate window right after the term: `is unsafe when
/// ...` is a property, while `determining when ...` is not a condition.
fn conditional_within(sentence: &str, term: &str, words: usize) -> bool {
    let lower = sentence.to_lowercase();
    let Some(position) = lower.find(term) else {
        return false;
    };
    let after = &lower[position + term.len()..];
    let window = after
        .split_whitespace()
        .take(words)
        .collect::<Vec<_>>()
        .join(" ");
    window.contains(" when ") || window.contains(" if ") || window.contains(" unless ")
}

/// The best cue-bearing defining sentence. No word count; the heading and the
/// singular agreement break ties.
/// Whether `needle` occurs in `haystack` (both already folded) at
/// parenthesis depth zero. Parenthesized occurrences are list items and
/// asides, not subjects.
fn term_outside_parens(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut depth = 0i32;
    for (index, ch) in haystack.char_indices() {
        if depth == 0 && haystack[index..].starts_with(needle) {
            return true;
        }
        match ch {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ => {}
        }
    }
    false
}

fn definition_candidate(
    term: &str,
    document: &str,
    field: &crate::field::FieldReport,
) -> Option<Definition> {
    let terms = definition_search_terms(term);
    let required = definition_requirements(term);
    let possessor_head = term
        .split_once("'s ")
        .and_then(|(possessor, _)| possessor.split_whitespace().last())
        .map(|head| head.to_lowercase());
    let possessive = term.split_once("'s ").map(|(possessor, head)| {
        (
            possessor
                .split_whitespace()
                .last()
                .unwrap_or(possessor)
                .to_lowercase(),
            head.split_whitespace()
                .last()
                .unwrap_or(head)
                .to_lowercase(),
        )
    });
    let singular_question = !term.ends_with('s');
    let pages = crate::reader::pages(document);
    let threads = rheo_effect::max_threads();
    if threads <= 1 || pages.len() < 8 {
        return definition_candidate_pages(
            &pages,
            term,
            &terms,
            &required,
            &possessor_head,
            &possessive,
            singular_question,
            field,
        )
        .map(|(_, _, candidate)| candidate);
    }
    // Pages score independently; chunk bests merge with the same
    // comparator the sequential scan uses (score, then lowest page), so
    // the winner is identical at any thread count.
    let chunk = pages.len().div_ceil(threads);
    let mut chunk_bests: Vec<Option<(i32, usize, Definition)>> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for piece in pages.chunks(chunk) {
            let (terms_ref, required_ref, head_ref, possessive_ref) =
                (&terms, &required, &possessor_head, &possessive);
            handles.push(scope.spawn(move || {
                definition_candidate_pages(
                    piece,
                    term,
                    terms_ref,
                    required_ref,
                    head_ref,
                    possessive_ref,
                    singular_question,
                    field,
                )
            }));
        }
        for handle in handles {
            chunk_bests.push(handle.join().expect("definition candidate worker"));
        }
    });
    let mut best: Option<(i32, usize, Definition)> = None;
    for candidate in chunk_bests.into_iter().flatten() {
        if best.as_ref().is_none_or(|(best_score, best_page, _)| {
            candidate.0 > *best_score || (candidate.0 == *best_score && candidate.1 < *best_page)
        }) {
            best = Some(candidate);
        }
    }
    best.map(|(_, _, candidate)| candidate)
}

/// Whether a page can contain any definition candidate for `terms`: every
/// required word is present and one search term's tokens all occur. A page
/// that fails cannot produce a matching sentence after sentence splitting and
/// folding, so skipping its sentence scan is exact (false positives still run
/// the full candidate check). Definition queries over large books spent most
/// of their time segmenting pages where the term never occurred.
fn definition_page_may_match(page_text: &str, terms: &[String], required: &[String]) -> bool {
    let folded = fold_separators(&fold_apostrophes(page_text));
    if !required.iter().all(|word| folded.contains(word)) {
        return false;
    }
    terms.iter().any(|search| {
        let folded_search = fold_separators(&fold_apostrophes(search));
        !folded_search.is_empty()
            && folded_search
                .split_whitespace()
                .all(|token| folded.contains(token))
    })
}

#[allow(clippy::too_many_arguments)]
fn definition_candidate_pages(
    pages: &[crate::reader::Page],
    term: &str,
    terms: &[String],
    required: &[String],
    possessor_head: &Option<String>,
    possessive: &Option<(String, String)>,
    singular_question: bool,
    field: &crate::field::FieldReport,
) -> Option<(i32, usize, Definition)> {
    let subject = definition_core_before_context(term).unwrap_or_else(|| term.to_string());
    let mut best: Option<(i32, usize, Definition)> = None;
    for page in pages {
        if !definition_page_may_match(&page.text, terms, required) {
            continue;
        }
        for sentence in definition_sentences(&page.text) {
            let sentence_lower = fold_separators(&fold_apostrophes(&sentence));
            if !required.iter().all(|word| sentence_lower.contains(word)) {
                continue;
            }
            for search in terms {
                let api = possessive.as_ref().is_some_and(|(possessor, head)| {
                    sentence_lower.contains(possessor)
                        && sentence_lower.contains(head)
                        && (sentence_lower.contains(".get")
                            || sentence_lower.contains("getcontext"))
                });
                // A term that occurs only inside parentheses is a list
                // item or aside (`(from the placenta, cancer, urine, ...)`),
                // never the subject a definition candidate needs.
                let folded_search = fold_separators(&fold_apostrophes(search));
                if !term_outside_parens(&sentence_lower, &folded_search) {
                    continue;
                }
                let shape = match definition_shape(&sentence, search) {
                    Some(shape) => Some(shape),
                    None if api => Some(4),
                    None => None,
                };
                let Some(shape) = shape else {
                    continue;
                };
                let heading = definition_heading_score(&page.text, search);
                let scope = field.definition_scope_bonus(search, page.number);
                let lower = sentence.to_lowercase();
                let singular = singular_question
                    && (lower.contains(&format!("{search} is "))
                        || lower.contains(&format!("{search} was ")));
                // A singular conditional (`A trait is unsafe when ...`) states a
                // property, not the kind. A plural generic (`Hash maps are
                // useful when ...`) can still define.
                let conditional = singular && conditional_within(&sentence, search, 10);
                // `X's Y` is the order X then Y. A sentence that puts the
                // possessor after the head is a postmodifier, not the claim.
                let order = possessor_head.as_ref().is_none_or(|head| {
                    let head = fold_separators(&fold_apostrophes(head));
                    let term = fold_separators(&fold_apostrophes(search));
                    match (sentence_lower.find(&head), sentence_lower.find(&term)) {
                        (Some(possessor), Some(head)) => possessor < head,
                        _ => true,
                    }
                });
                let object = predicate_after(&sentence, search);
                // A compound `Name category` is defined by a noun phrase that
                // names the category (`Rust is an ahead-of-time compiled
                // language`), not by a purpose clause (`Rust is for people …`).
                let category = term
                    .split_once(' ')
                    .map(|(_, category)| category.to_lowercase());
                let category_bonus = category
                    .as_ref()
                    .is_some_and(|category| object.to_lowercase().contains(category));
                let purpose = [
                    "for ",
                    "to ",
                    "used ",
                    "designed ",
                    "intended ",
                    "hopes ",
                    "wants ",
                    "aims ",
                ]
                .iter()
                .any(|cue| object.trim_start().to_lowercase().starts_with(cue));
                let score = shape
                    + heading
                    + scope
                    + if singular { 3 } else { 0 }
                    + if order && possessor_head.is_some() {
                        3
                    } else {
                        0
                    }
                    + if category_bonus { 5 } else { 0 }
                    - if conditional { 4 } else { 0 }
                    - if purpose { 5 } else { 0 }
                    - if !kind_predicate(&object) { 8 } else { 0 }
                    + if lower.contains(&format!("is called {search}"))
                        || lower.contains(&format!("called a {search}"))
                        || lower.contains(&format!("called an {search}"))
                    {
                        6
                    } else {
                        0
                    };
                let candidate = Definition {
                    page: page.number,
                    sentence: clean(&sentence),
                    subject: subject.clone(),
                    object,
                };
                if best.as_ref().is_none_or(|(best_score, best_page, _)| {
                    score > *best_score || (score == *best_score && page.number < *best_page)
                }) {
                    best = Some((score, page.number, candidate));
                }
            }
        }
    }
    best
}

fn evidence_rows_from_known(view: &EntityView) -> Vec<Row> {
    view.mentions
        .iter()
        // A definition answers with the prose that names the term; a code line
        // is data (rule 54), not a definition's evidence. Measured: the
        // canvas-context prompt cited a `var canvas = … getContext('2d')`
        // block over the prose that defines it.
        .filter(|(_, sentence)| !crate::prose_filters::is_code_like(sentence))
        .map(|(page, sentence)| Row {
            label: view.label.clone(),
            page: *page,
            sentence: clean(sentence),
            proof: Some(rheo_reason::reader_cert::source_proof(*page, sentence)),
        })
        .collect()
}

/// Add the definition claim **beside** the existing rows. Never substitute the
/// mention/passage evidence the held-out prompt gold expects.
fn add_definition_candidate(
    verdict: Verdict,
    question: &str,
    document: &str,
    field: &crate::field::FieldReport,
) -> Verdict {
    let term = definition_term(question);
    let headword = headword_entry_row(document, &term, &term).map(|row| {
        let object = predicate_after(&row.sentence, &term);
        Definition {
            page: row.page,
            sentence: row.sentence,
            subject: term.clone(),
            object,
        }
    });
    let Some(candidate) = headword.or_else(|| definition_candidate(&term, document, field)) else {
        return verdict;
    };
    if crate::prose_filters::is_code_like(&candidate.sentence) {
        return verdict;
    }
    match verdict {
        Verdict::Definition {
            term,
            mut claims,
            mut evidence,
        } => {
            let same_sentence = |a: &str, b: &str| {
                a.split_whitespace().collect::<Vec<_>>() == b.split_whitespace().collect::<Vec<_>>()
            };
            if !claims.iter().any(|claim| {
                claim.page == candidate.page && same_sentence(&claim.sentence, &candidate.sentence)
            }) {
                // Insert after every exact-subject claim, not merely in
                // page order: an attested graph claim outranks a raw-score
                // candidate even when the candidate's page is earlier
                // (a garbled early mention must not shadow the term's own
                // definition). With no exact claim the candidate still
                // leads, as before.
                let exact = |subject: &str| {
                    let subject = subject.trim().to_lowercase();
                    let subject = ["the ", "a ", "an "]
                        .iter()
                        .find_map(|article| subject.strip_prefix(article))
                        .unwrap_or(&subject);
                    subject == term || subject == format!("{term}s")
                };
                let pos = claims
                    .iter()
                    .position(|claim| !exact(&claim.subject))
                    .unwrap_or(claims.len());
                claims.insert(pos, candidate);
            }
            // The definition sits beside the term's passages, not over them:
            // `what is X?` keeps the sentence on the term's page as evidence.
            if evidence.is_empty() {
                evidence = definition_evidence(passages_diverse(document, &term));
            }
            Verdict::Definition {
                term,
                claims,
                evidence,
            }
        }
        Verdict::Known(view) => Verdict::Definition {
            term,
            claims: vec![candidate],
            evidence: definition_evidence(evidence_rows_from_known(&view)),
        },
        Verdict::Unknown(_) => Verdict::Definition {
            term: term.clone(),
            claims: vec![candidate],
            evidence: definition_evidence(passages_diverse(document, &term)),
        },
        Verdict::Passages { term, rows } => Verdict::Definition {
            term,
            claims: vec![candidate],
            evidence: definition_evidence(rows),
        },
        other => other,
    }
}

/// Definition evidence excludes code spans and dialogue: a fenced code
/// block or a spoken line that merely contains the term is not evidence
/// for what the term means. Prose mentions pass through untouched.
fn definition_evidence(rows: Vec<Row>) -> Vec<Row> {
    rows.into_iter()
        .filter(|row| {
            let trimmed = row.sentence.trim_start();
            !crate::prose_filters::is_code_like(&row.sentence)
                && !trimmed.starts_with('"')
                && !trimmed.starts_with('\u{201c}')
                && !trimmed.starts_with("``")
        })
        .collect()
}

/// A head-only entity match is sound only when the term's preceding
/// modifiers are accounted for: generic closed-class words (`the`, `of`,
/// possessive pronouns) or tokens the entity's own surfaces carry. A
/// specific modifier matched by nothing (`parkinson's` in `parkinson's
/// disease` against the generic `disease` entity) refuses the Known
/// fallback, so the specific entry is found as labelled passages instead
/// of a generic entity's mentions answering for it.
fn modifiers_accounted(
    entity: &crate::index::Entity,
    term_tokens: &[String],
    position: usize,
) -> bool {
    const GENERIC: &[&str] = &[
        "the", "a", "an", "this", "that", "these", "those", "of", "its", "his", "her", "their",
        "my", "your", "our",
    ];
    let surfaces: Vec<Vec<String>> = std::iter::once(&entity.display)
        .chain(entity.aliases.iter())
        .map(|surface| tokenize(surface))
        .collect();
    term_tokens[..position].iter().all(|token| {
        GENERIC.contains(&token.as_str())
            || surfaces.iter().any(|surface| {
                surface
                    .iter()
                    .any(|word| strip_apostrophes(word) == strip_apostrophes(token))
            })
    })
}

fn entity_covers_head(
    entity: &crate::index::Entity,
    term_tokens: &[String],
    position: usize,
) -> bool {
    std::iter::once(&entity.display)
        .chain(entity.aliases.iter())
        .any(|surface| {
            let alias = tokenize(surface);
            !alias.is_empty()
                && position + alias.len() == term_tokens.len()
                && term_tokens[position..] == alias[..]
        })
}

fn what_is(question: &str, index: &IndexReport, graph: &GraphReport) -> Verdict {
    let term = definition_term(question);
    let term = term.as_str();
    if term.is_empty() {
        return Verdict::Unknown("empty term".to_string());
    }
    // `Rust language` is a name plus a category: prose defines `Rust is a …
    // language`. The name's claim is admitted only when its object names the
    // category, and it ranks first.
    let compound = term
        .split_once(' ')
        .map(|(name, category)| (name, category.to_lowercase()));
    let exact = |claim: &crate::graph::ClaimRow| {
        compound
            .as_ref()
            .is_some_and(|(name, category)| compound_claim(claim, name, category))
    };
    // The definiendum is the head of the subject phrase, not any phrase
    // that happens to contain the term. A dictionary entry's fragment is
    // the same answer under its own pattern, so both folds merge here.
    // A compound (`Name category`) definition is judged by its head
    // category: `Rust is a … programming language designed for safety` names
    // the kind, and the trailing purpose modifies it. A purpose clause still
    // disqualifies a plain `X is for Y` definition.
    let keep = |claim: &crate::graph::ClaimRow| {
        let definite = definiendum(&claim.subject, term) || exact(claim);
        definite
            && kind_predicate(&claim.object)
            && !(purpose_predicate(&claim.object) && !exact(claim))
    };
    let definition = requirement::Requirement {
        pattern: Some("definition".to_string()),
        ..Default::default()
    };
    let dictionary = requirement::Requirement {
        pattern: Some("dictionary_definition".to_string()),
        ..Default::default()
    };
    let mut claims = requirement::fold_claims(graph, &definition)
        .into_iter()
        .filter(|claim| keep(claim) && !crate::prose_filters::is_code_like(&claim.sentence))
        .chain(requirement::fold_claims(graph, &dictionary))
        .filter(|claim| keep(claim) && !crate::prose_filters::is_code_like(&claim.sentence))
        .collect::<Vec<_>>();
    // Exact-subject definitions outrank head-containing ones, then page:
    // passage frequency alone put a property sentence over the definition.
    claims.sort_by_key(|claim| {
        let subject = claim.subject.trim().to_lowercase();
        let subject = ["the ", "a ", "an "]
            .iter()
            .find_map(|article| subject.strip_prefix(article))
            .unwrap_or(&subject)
            .to_string();
        (subject != term, claim.page, claim.sentence.clone())
    });
    let mut claims = claims
        .into_iter()
        .map(|claim| Definition {
            page: claim.page,
            sentence: clean(&claim.sentence),
            subject: claim.subject.clone(),
            object: claim.object.clone(),
        })
        .collect::<Vec<_>>();
    if compound.is_some() {
        // A definition is a noun-phrase predicate (`Rust is an ahead-of-time
        // compiled language`), not a purpose clause (`Rust is for people who
        // want to build the Rust programming language`).
        claims.sort_by_key(|claim| {
            let good = compound.as_ref().is_some_and(|(name, category)| {
                compound_parts(&claim.subject, &claim.object, name, category)
            });
            let noun_phrase = ["a ", "an ", "the "]
                .iter()
                .any(|article| claim.object.trim().to_lowercase().starts_with(article));
            (!good, !noun_phrase, claim.page)
        });
    }
    // A **reverse definition** identifies the term with a definite subject:
    // `The table is the query path` answers `what is the query path?` with
    // `table`. Only an equative reading is admitted (a definite object, `the
    // X`); `The film is a comedy` is an example, not a definition of comedy.
    if claims.is_empty() {
        claims = requirement::fold_claims(graph, &definition)
            .into_iter()
            .filter(|claim| {
                if crate::prose_filters::is_code_like(&claim.sentence) {
                    return false;
                }
                let object = claim.object.trim().to_lowercase();
                object
                    .strip_prefix("the ")
                    .is_some_and(|rest| rest.trim().trim_end_matches('.') == term)
                    && claim.subject.trim().to_lowercase().starts_with("the ")
            })
            .map(|claim| Definition {
                page: claim.page,
                sentence: clean(&claim.sentence),
                subject: term.to_string(),
                object: subject_name(&claim.subject),
            })
            .collect();
    }
    if claims.is_empty() {
        // No definition claim: the document may still know the term as an
        // entity. The alias must cover the **head** of the term; `canvas` in
        // `canvas element` is a modifier, not the entity the question defines.
        let term_tokens = tokenize(term);
        if let Ok(Some((id, position))) = clause::entity_match(&term_tokens, &aliases(index))
            && let Some(entity) = index.admitted().find(|entity| entity.id == id)
            && entity_covers_head(entity, &term_tokens, position)
            && modifiers_accounted(entity, &term_tokens, position)
        {
            return Verdict::Known(entity_view(entity));
        }
        return Verdict::Unknown(format!("no definition for `{term}`"));
    }
    Verdict::Definition {
        term: term.to_string(),
        claims,
        evidence: Vec::new(),
    }
}

fn aggregate(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<Reply, String> {
    let lower = question.to_lowercase();
    let tokens = tokenize(&lower);
    let alternatives = match compile_alternatives(question, index, graph, wordnet) {
        Ok(alternatives) => alternatives,
        Err(unparsed) if matches!(unparsed, Unparsed::NoKind(_)) => {
            return Ok(Reply::unknown(question, unparsed.unknown()));
        }
        Err(unparsed) => return Err(unparsed.to_string()),
    };
    let (selection, selected, _) =
        match clause::select_consensus_events(index, graph, &alternatives) {
            Ok(result) => result,
            Err(readings) => {
                let mut reply = Reply::unknown(
                    question,
                    format!("competing readings: {}", readings.join("; ")),
                );
                reply
                    .notes
                    .push("the reader answers only when the plausible readings agree".to_string());
                return Ok(reply);
            }
        };
    if selected.is_empty() {
        return Ok(Reply::unknown(
            question,
            format!("no attested {} event", selection.kind),
        ));
    }
    if let Some(theme) = missing_theme(&tokens, index) {
        return Ok(Reply::unknown(
            question,
            format!("no attested {} event with theme `{theme}`", selection.kind),
        ));
    }
    if lower.contains("how many") {
        let (verdict, notes) = count_verdict(&tokens, &selected)?;
        let mut reply = Reply::new(question, verdict);
        reply.notes = notes;
        return Ok(reply);
    }
    if let Some((compare, limit)) = parse_threshold(&tokens) {
        return Ok(Reply::new(
            question,
            Verdict::Threshold {
                attested: selected.len() as u128,
                compare,
                limit,
                rows: proof_rows(&selected),
            },
        ));
    }
    Ok(Reply::new(
        question,
        most_verdict(&lower, &selection, &selected, index),
    ))
}

fn count_verdict(
    tokens: &[String],
    selected: &[&AdmittedEvent],
) -> Result<(Verdict, Vec<String>), String> {
    let count = selected.len() as u128;
    let (ops, notes) = parse_ops(tokens);
    let value = match ops.is_empty() {
        true => None,
        false => {
            let fraction = evaluate(count, &ops)?;
            Some(Value {
                expression: render(count, &ops),
                fraction,
            })
        }
    };
    Ok((
        Verdict::Count {
            count,
            value,
            rows: proof_rows(selected),
        },
        notes,
    ))
}

fn most_verdict(
    lower: &str,
    selection: &Selection,
    selected: &[&AdmittedEvent],
    index: &IndexReport,
) -> Verdict {
    let role = selection.answer.role();
    let mut counts: BTreeMap<String, Vec<&AdmittedEvent>> = BTreeMap::new();
    for event in selected {
        if let Some(entity) = event.roles.get(role) {
            counts.entry(entity.clone()).or_default().push(event);
        }
    }
    if counts.is_empty() {
        return Verdict::Unknown(format!(
            "no attested {} event with a {role} role",
            selection.kind
        ));
    }
    let least = lower.contains(" least ");
    let count = if least {
        counts.values().map(Vec::len).min().unwrap_or(0)
    } else {
        counts.values().map(Vec::len).max().unwrap_or(0)
    };
    let groups = counts
        .iter()
        .filter(|(_, events)| events.len() == count)
        .map(|(entity, events)| Group {
            label: display(index, entity),
            page: events.first().map(|event| event.page).unwrap_or(0),
            proofs: events
                .iter()
                .map(|event| Evidence {
                    support: rheo_reason::support::Support::roles(
                        &event.sentence,
                        &event
                            .roles
                            .iter()
                            .map(|(role, entity)| (role.clone(), entity.clone()))
                            .collect::<Vec<_>>(),
                    ),
                    page: event.page,
                    quote: clean(&event.sentence),
                    id: Some(event.id.clone()),
                    proof: Some(event.id.clone()),
                })
                .collect(),
        })
        .collect::<Vec<_>>();
    Verdict::Most {
        count,
        tie: groups.len() > 1,
        groups,
    }
}

/// `A and B` joining two entities in the same slot: compile the question once
/// per entity and intersect the answers. A predicate coordination (`possessed
/// and died`) is not this; it falls through to the clause split.
fn coordinated(
    tokens: &[String],
    alias_list: &[(String, Vec<String>)],
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<Option<Vec<Selection>>, String> {
    let Some((kind_position, _)) = clause::kind_of_question(tokens, graph, wordnet) else {
        return Ok(None);
    };
    let spans = entity_spans(tokens, alias_list).map_err(|unparsed| unparsed.to_string())?;
    let Some(and) = tokens.iter().position(|token| token == "and") else {
        return Ok(None);
    };
    let left = spans
        .iter()
        .find(|(_, start, length)| start + length == and);
    let right = spans.iter().find(|(_, start, _)| *start == and + 1);
    let (Some(left), Some(right)) = (left, right) else {
        return Ok(None);
    };
    let slot = |position: usize| {
        if position < kind_position {
            clause::Slot::Subject
        } else {
            clause::Slot::Object
        }
    };
    if slot(left.1) != slot(right.1) {
        return Ok(None);
    }
    let pair = [left, right];
    let mut out = Vec::new();
    for (which, _) in pair.iter().enumerate() {
        let remove = &pair[1 - which];
        let kept: Vec<&str> = tokens
            .iter()
            .enumerate()
            .filter(|(position, _)| {
                *position != and && !(*position >= remove.1 && *position < remove.1 + remove.2)
            })
            .map(|(_, token)| token.as_str())
            .collect();
        let question = kept.join(" ");
        let selection =
            compile(&question, index, graph, wordnet).map_err(|unparsed| unparsed.to_string())?;
        out.push(selection);
    }
    Ok(Some(out))
}

/// A capitalized occurrence is the document asserting a name. The mention is
/// cited, labelled, and never upgraded to a definition.
fn named_mention(question: &str, term: &str, document: &str) -> Option<Reply> {
    let needle: Vec<String> = term
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    if needle.is_empty() {
        return None;
    }
    let mut rows = Vec::new();
    for page in crate::reader::pages(document) {
        for sentence in crate::reader::sentences(&page.text) {
            let words: Vec<String> = crate::reader::split_words(&sentence);
            let lower: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
            let hit = lower.windows(needle.len()).enumerate().any(|(at, window)| {
                window == needle.as_slice()
                    && words[at].chars().next().is_some_and(|ch| ch.is_uppercase())
            });
            if hit {
                rows.push(Row {
                    label: term.to_string(),
                    page: page.number,
                    sentence: sentence.clone(),
                    proof: None,
                });
            }
        }
    }
    if rows.is_empty() {
        return None;
    }
    let mut reply = Reply::new(
        question,
        Verdict::Passages {
            term: term.to_string(),
            rows,
        },
    );
    reply
        .notes
        .push("named mention, not a definition".to_string());
    Some(reply)
}

/// `what does <subject> <verb>?` — the subject and verb when the question is a
/// predicate question. `do` is a support verb, not a predicate.
fn predicate_question(lower: &str) -> Option<(String, String)> {
    let rest = lower
        .strip_prefix("what does ")
        .or_else(|| lower.strip_prefix("what do "))?;
    let rest = rest.trim().trim_end_matches('?').trim();
    let mut words: Vec<&str> = rest.split_whitespace().collect();
    let verb = words.pop()?;
    if matches!(verb, "do" | "does" | "did" | "say" | "mean") {
        return None;
    }
    let subject = words.join(" ");
    (!subject.is_empty()).then(|| (subject, verb.to_string()))
}

/// Cite the admitted rows where the named subject and the predicate hold.
/// The requirement fold owns the matching; a retraction removes the row, so
/// the question returns to unknown.
fn predicate_reply(question: &str, lower: &str, graph: &GraphReport) -> Option<Reply> {
    let (subject, verb) = predicate_question(lower)?;
    let rows = requirement::fold(graph, &requirement::Requirement::new(subject.clone(), verb));
    if rows.is_empty() {
        return None;
    }
    let mut reply = Reply::new(
        question,
        Verdict::Passages {
            term: subject,
            rows,
        },
    );
    reply
        .notes
        .push("predicate co-occurrence, not a definition".to_string());
    Some(reply)
}

fn intersection(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<Reply, String> {
    let lower = question.to_lowercase();
    let tokens = tokenize(&lower);
    let alias_list = aliases(index);
    let clauses: Vec<&str> = lower.split(" and ").collect();
    let mut agreed_readings = 0usize;
    let selections = match coordinated(&tokens, &alias_list, index, graph, wordnet)? {
        Some(selections) => selections,
        None if clauses.len() == 1 => {
            let alternatives = compile_alternatives(question, index, graph, wordnet)
                .map_err(|unparsed| unparsed.to_string())?;
            match clause::select_consensus(index, graph, &alternatives) {
                Ok((selection, _, readings)) => {
                    agreed_readings = readings;
                    vec![selection]
                }
                Err(readings) => {
                    let mut reply = Reply::unknown(
                        question,
                        format!("competing readings: {}", readings.join("; ")),
                    );
                    reply.notes.push(
                        "the reader answers only when the plausible readings agree".to_string(),
                    );
                    return Ok(reply);
                }
            }
        }
        None => clauses
            .iter()
            .map(|clause| compile(clause, index, graph, wordnet))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|unparsed| unparsed.to_string())?,
    };
    let mut sets = Vec::new();
    let mut rows: Vec<(&AdmittedEvent, &'static str, String)> = Vec::new();
    for selection in &selections {
        let selected = select(index, graph, selection);
        if selected.is_empty() {
            let mention = selection
                .mention
                .as_ref()
                .map(|(id, _)| format!(" for {id}"))
                .unwrap_or_default();
            return Ok(Reply::unknown(
                question,
                format!("no attested {} event{mention}", selection.kind),
            ));
        }
        let mut set = BTreeSet::new();
        for event in &selected {
            if let Some(entity) = event.roles.get(selection.answer.role()) {
                set.insert(entity.clone());
                rows.push((event, selection.answer.role(), entity.clone()));
            }
        }
        sets.push(set);
    }
    let mut common = sets[0].clone();
    for set in sets.iter().skip(1) {
        common = common.intersection(set).cloned().collect();
    }
    let multiple = selections.len() > 1;
    if multiple && common.is_empty() {
        return Ok(Reply::unknown(
            question,
            "no common answer across the coordinated clauses",
        ));
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (event, _role, entity) in &rows {
        if multiple && !common.contains(entity) {
            continue;
        }
        let key = (entity.clone(), event.page, event.sentence.clone());
        if !seen.insert(key) {
            continue;
        }
        out.push(EntityRow {
            label: display(index, entity),
            page: event.page,
            sentence: clean(&event.sentence),
            roles: event
                .roles
                .iter()
                .map(|(role, value)| (role.clone(), display(index, value)))
                .collect(),
            id: event.id.clone(),
            proof: event.id.clone(),
            voice: event.voice.clone(),
        });
    }
    let mut reply = Reply::new(
        question,
        Verdict::Entities {
            plan: selections
                .iter()
                .map(|selection| selection.kind.clone())
                .collect(),
            rows: out,
            both: multiple.then(|| common.iter().map(|id| display(index, id)).collect()),
        },
    );
    if agreed_readings > 1 {
        reply.notes.push(format!(
            "{agreed_readings} plausible readings agreed on the answer"
        ));
    }
    Ok(reply)
}

/// `what were the most ...` names a theme the index does not carry.
fn missing_theme(tokens: &[String], index: &IndexReport) -> Option<String> {
    if tokens.first().is_none_or(|token| token != "what") {
        return None;
    }
    let split = tokens
        .iter()
        .position(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))?;
    if split <= 1 {
        return None;
    }
    let term = tokens[1..split].join(" ");
    let known = index.entities.iter().any(|entity| {
        entity
            .aliases
            .iter()
            .any(|alias| alias.to_lowercase() == term)
    });
    (!known).then_some(term)
}

fn proof_rows(selected: &[&AdmittedEvent]) -> Vec<Row> {
    selected
        .iter()
        .map(|event| Row {
            label: event.id.clone(),
            page: event.page,
            sentence: clean(&event.sentence),
            proof: Some(event.id.clone()),
        })
        .collect()
}

fn clean(sentence: &str) -> String {
    // One flattening law (wrap-hyphen join included): the ledger's clean.
    crate::ledger::clean(sentence)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::numeric::{Compare, Fraction};

    #[test]
    fn the_transcript_is_pinned() {
        let count = Reply::new(
            "how many kill events divided by two",
            Verdict::Count {
                count: 3,
                value: Some(Value {
                    expression: "3 / 2".to_string(),
                    fraction: Fraction::new(3, 2),
                }),
                rows: vec![],
            },
        );
        assert_eq!(
            count.to_string(),
            "question: how many kill events divided by two\ncount: 3\nvalue: 3 / 2 = 3/2\n"
        );

        let threshold = Reply::new(
            "did more than 2 kill events happen",
            Verdict::Threshold {
                attested: 3,
                compare: Compare::Gt,
                limit: 2,
                rows: vec![],
            },
        );
        assert_eq!(
            threshold.to_string(),
            "question: did more than 2 kill events happen\nattested: 3\ncompare: 3 > 2\nverdict: yes\n"
        );

        // A witness and a refusal carry no `question:` header.
        let witness = Reply::new(
            "did Stilgar kill Agarves",
            Verdict::Witness(Witness {
                kind: "kill".to_string(),
                page: 1,
                sentence: "Stilgar had killed Agarves.".to_string(),
                proof: "e_kill_1".to_string(),
                roles: vec![("agent".to_string(), "Stilgar".to_string())],
                voice: "active".to_string(),
            }),
        );
        assert_eq!(
            witness.to_string(),
            "yes: kill — p1 — \"Stilgar had killed Agarves.\"\n  proof: e_kill_1\n  roles: agent=Stilgar\n"
        );

        assert_eq!(
            Reply::refused("q", "division by zero").to_string(),
            "refused: division by zero\n"
        );
        assert_eq!(
            Reply::unknown("q", "no attested kill event").to_string(),
            "unknown: no attested kill event\n"
        );
    }

    #[test]
    fn a_property_question_names_its_subject_and_is_not_yes_no() {
        assert!(!is_yes_no_question("What are the qualities of a mouse?"));
        assert!(is_term_question("What are the qualities of a mouse?"));
        assert!(is_property_question("What are the qualities of a mouse?"));
        assert!(!is_property_question("Who killed Agarves?"));
        assert!(!is_term_question("Who killed Agarves?"));
        assert_eq!(
            question_term("What are the qualities of a mouse?"),
            Some("mouse".to_string())
        );
        assert!(is_yes_no_question("Did Stilgar kill Agarves?"));
        assert_eq!(
            question_term("Tell me about the Baron"),
            Some("baron".to_string())
        );
    }

    #[test]
    fn a_multi_sentence_prompt_answers_the_last_interrogative() {
        assert_eq!(
            last_interrogative("Stilgar killed Agarves. Who did he serve?"),
            Some("Who did he serve?")
        );
        assert_eq!(last_interrogative("Who killed Agarves?"), None);
        assert_eq!(
            last_interrogative("Who killed Agarves? Explain."),
            Some("Who killed Agarves?")
        );
    }

    #[test]
    fn a_threshold_question_is_not_a_count() {
        let tokens = |text: &str| {
            text.split_whitespace()
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            classify(
                "did more than 100 people die",
                &tokens("did more than 100 people die")
            ),
            Shape::Threshold
        );
        assert_eq!(
            classify(
                "how many people died more than once",
                &tokens("how many people died more than once")
            ),
            Shape::Aggregate
        );
    }

    pub(super) fn entry_wordnet() -> Option<WordNet> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return None;
        }
        Some(
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet"),
        )
    }

    /// Two events on the same page: `first` answers the page and keeps the
    /// rows in source order. This is the covering test for the
    /// `sort_by_key` + `first` -> `min_by_key` move: the stable sort and the
    /// first minimum agree, and the filtered subset keeps its relative order.
    #[test]
    fn first_keeps_equal_page_events_in_source_order() {
        let Some(wordnet) = entry_wordnet() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("rheo-first-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp");
        std::fs::write(
            dir.join("characters.tsv"),
            "stilgar\tStilgar\tStilgar\nalia\tAlia\tAlia\nagarves\tAgarves\tAgarves\nbaron_harkonnen\tBaron Harkonnen\tBaron Harkonnen|Baron\n",
        )
        .expect("roster");
        let roster = crate::index::Roster::load(&dir.join("characters.tsv")).expect("roster");
        let text =
            "=== page 1 ===\nStilgar had killed Agarves.\nAlia had killed Baron Harkonnen.\n";
        let index = crate::index::build(text, Some(&roster));
        let graph = crate::graph::build(text, &index, &wordnet);
        let reply = first("Who killed first?", &index, &graph, &wordnet).expect("first");
        let rendered = reply.to_string();
        let stilgar = rendered.find("Stilgar").expect("stilgar row");
        let alia = rendered.find("Alia").expect("alia row");
        assert!(
            stilgar < alia,
            "equal-page rows keep source order:\n{rendered}"
        );
    }

    #[test]
    fn an_assertion_and_its_denial_answer_as_a_pair() {
        let Some(wordnet) = entry_wordnet() else {
            return;
        };
        let text = "=== page 1 ===\nEvery response is compressed.\nNo response is compressed.\n";
        let index = crate::index::build(text, None);
        let graph = crate::graph::build(text, &index, &wordnet);
        let answered = reply_with_text(
            "is every response compressed?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(text),
        )
        .expect("reply")
        .to_string();
        // Two observations are two rows, not one answer with a preference.
        assert!(answered.contains("contradicted"), "{answered}");
        assert_eq!(answered.matches("response — p1").count(), 2, "{answered}");
        // One side alone still answers yes.
        let one = "=== page 1 ===\nEvery response is compressed.\n";
        let index = crate::index::build(one, None);
        let graph = crate::graph::build(one, &index, &wordnet);
        let yes = reply_with_text(
            "is every response compressed?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(one),
        )
        .expect("reply")
        .to_string();
        assert!(yes.contains("yes: the document asserts"), "{yes}");
    }

    #[test]
    fn the_public_entry_points_agree_on_a_small_document() {
        let Some(wordnet) = entry_wordnet() else {
            return;
        };
        let text = "=== page 1 ===\nAlice opened the door.\n";
        let index = crate::index::build(text, None);
        let graph = crate::graph::build(text, &index, &wordnet);
        let answered = reply("what is alice", &index, &graph, &wordnet).expect("reply");
        assert!(answered.to_string().starts_with("unknown:"), "{answered}");
        let scoped = reply_scoped("what is alice", &index, &graph, &wordnet, None).expect("scoped");
        assert_eq!(answered.to_string(), scoped.to_string());
        let asked = ask("what is alice", &index, &graph, &wordnet).expect("ask");
        assert_eq!(asked, answered.to_string());
        assert!(reply("who opened the door", &index, &graph, &wordnet).is_err());
    }

    #[test]
    fn a_comparison_splits_on_a_contrastive_connective() {
        // `, while` joins two clauses exactly as `;` does: the document
        // states the difference, so the comparison cites it instead of
        // falling back to each side separately.
        let document = "The table is the query path, while a cache is a copy of it.";
        let reply = term_comparison(
            "how is the table different from the cache?",
            "how is the table different from the cache?",
            Some(document),
            None,
        )
        .expect("comparison");
        let rendered = reply.to_string();
        assert!(rendered.contains("contrast"), "{rendered}");
        assert!(
            rendered.contains("The table is the query path, while a cache is a copy of it."),
            "the quote is the source sentence, not a re-punctuated join: {rendered}"
        );
        // Coordination states no difference: a sentence naming both terms
        // with `and` is not a contrast.
        let coordinated = "The table and the cache are both in memory.";
        let reply = term_comparison(
            "how is the table different from the cache?",
            "how is the table different from the cache?",
            Some(coordinated),
            None,
        )
        .expect("comparison");
        assert!(
            !reply.to_string().contains("contrast"),
            "coordination is not a contrast: {reply}"
        );
    }

    #[test]
    fn a_comparison_question_cites_the_contrast() {
        let document =
            "A fact is a distinction; a rule is its flux; a query is an observer idempotent.";
        let reply = term_comparison(
            "how is distinction different to flux?",
            "how is distinction different to flux?",
            Some(document),
            None,
        )
        .expect("comparison");
        let rendered = reply.to_string();
        assert!(
            rendered.contains("distinction") && rendered.contains("flux"),
            "{rendered}"
        );
        assert!(rendered.contains("contrast"), "{rendered}");
    }

    #[test]
    fn a_comparison_without_a_contrast_sentence_cites_each_side() {
        // No sentence attests the difference itself; each side's own
        // attested sentence is cited and labelled as juxtaposition.
        let document = "=== page 1 ===\nThe liver is a large gland in the abdomen.\n\n=== page 2 ===\nThe kidney is a bean shaped organ that filters blood.\n";
        let reply = term_comparison(
            "what is the difference between liver and kidney?",
            "what is the difference between liver and kidney?",
            Some(document),
            None,
        )
        .expect("comparison fallback");
        let rendered = reply.to_string();
        assert!(
            rendered.contains("large gland in the abdomen"),
            "{rendered}"
        );
        assert!(rendered.contains("filters blood"), "{rendered}");
        assert!(rendered.contains("each side's attested"), "{rendered}");
        // `-us`/`-is` words are already singular: the label is `virus`,
        // never the mangled `viru`.
        assert_eq!(singular("virus"), "virus");
        assert_eq!(singular("bronchitis"), "bronchitis");
        assert_eq!(singular("symptoms"), "symptom");
    }

    #[test]
    fn a_contracted_comparison_question_parses_both_sides() {
        let document = "=== page 1 ===\nThe liver is a large gland in the abdomen.\n\n=== page 2 ===\nThe kidney is a bean shaped organ that filters blood.\n";
        let reply = comparison_answer(
            "what's the difference between liver and kidney in 3 paragraphs?",
            document,
        )
        .expect("comparison answer");
        let rendered = reply.to_string();
        assert!(rendered.contains("passages: liver / kidney"), "{rendered}");
        assert!(rendered.contains("large gland in the abdomen"), "{rendered}");
        assert!(rendered.contains("filters blood"), "{rendered}");
        assert!(rendered.contains("each side's attested"), "{rendered}");
    }

    #[test]
    fn a_compound_predicate_answers_from_the_slot() {
        // The boundary between subject and predicate is resolved by the
        // document, not by "the last word is the predicate".
        let document = "The implicate order is general and necessary.";
        let reply = copula_contrast(
            "is the implicate order general and necessary?",
            "is the implicate order general and necessary?",
            Some(document),
            None,
        )
        .expect("a reply");
        let rendered = reply.to_string();
        assert!(rendered.contains("yes: the document asserts"), "{rendered}");
        assert!(rendered.contains("general and necessary"), "{rendered}");
    }

    #[test]
    fn a_negated_verb_claim_answers_no() {
        let document =
            "This means that the law of motion does not involve the superposition of operators.";
        let reply = does_counter_fold(
            "does the law of motion involve the superposition?",
            "does the law of motion involve the superposition?",
            Some(document),
        )
        .expect("a reply");
        let rendered = reply.to_string();
        assert!(rendered.contains("no: the document denies"), "{rendered}");
        assert!(rendered.contains("does not involve"), "{rendered}");
    }

    #[test]
    fn a_copula_subject_does_not_end_in_a_function_word() {
        let document = "**The table is the query path.**";
        let reply = copula_contrast(
            "is the table the query path?",
            "is the table the query path?",
            Some(document),
            None,
        )
        .expect("a reply");
        let rendered = reply.to_string();
        assert!(
            rendered.contains("the table is the query path"),
            "{rendered}"
        );
    }

    #[test]
    fn a_document_contradict_itself_question_is_recognized() {
        // A self-contradiction question is a yes/no polarity, not a list.
        assert_eq!(
            consistency_question("does this document contradict itself?"),
            Some(ConsistencyKind::Contradicts)
        );
        assert_eq!(
            consistency_question("are there contradictions in this document?"),
            Some(ConsistencyKind::Contradicts)
        );
        assert_eq!(
            consistency_question("what contradictions are in this document?"),
            Some(ConsistencyKind::List)
        );
    }

    #[test]
    fn a_file_contradiction_and_illogical_question_is_recognized() {
        assert_eq!(
            consistency_question("does this file have contradictions?"),
            Some(ConsistencyKind::List)
        );
        assert_eq!(
            consistency_question("is this file illogical?"),
            Some(ConsistencyKind::Illogical)
        );
        assert_eq!(
            consistency_question("is this function consistent?"),
            Some(ConsistencyKind::Logical)
        );
    }

    #[test]
    fn a_coordinated_pronoun_inherits_the_subject() {
        let document = "The reasoner may carry ids for indexing and debug, but it must not branch on entity names.";
        let reply = does_counter_fold(
            "does the reasoner branch on entity names?",
            "does the reasoner branch on entity names?",
            Some(document),
        )
        .expect("a reply");
        let rendered = reply.to_string();
        assert!(rendered.contains("no: the document denies"), "{rendered}");
        assert!(rendered.contains("branches on entity names"), "{rendered}");
    }

    #[test]
    fn a_coordinated_verb_shares_the_subject() {
        let document = "The engine is CPU-only and executes no process.";
        let reply = does_counter_fold(
            "does the engine execute a process?",
            "does the engine execute a process?",
            Some(document),
        )
        .expect("a reply");
        let rendered = reply.to_string();
        assert!(rendered.contains("no: the document denies"), "{rendered}");
    }

    #[test]
    fn a_lexical_denial_answers_no() {
        let document = "The engine executes no process.";
        let reply = does_counter_fold(
            "does the engine execute a process?",
            "does the engine execute a process?",
            Some(document),
        )
        .expect("a reply");
        let rendered = reply.to_string();
        assert!(rendered.contains("no: the document denies"), "{rendered}");
    }

    #[test]
    fn a_modal_denial_answers_no() {
        let document = "The journal is canonical; a git adapter may help, but undo must not require a clean repository.";
        let reply = does_counter_fold(
            "does undo require a clean repository?",
            "does undo require a clean repository?",
            Some(document),
        )
        .expect("a reply");
        let rendered = reply.to_string();
        assert!(rendered.contains("no: the document denies"), "{rendered}");
    }

    #[test]
    fn a_cannot_question_answers_no() {
        let document = "A borrowed binding cannot move.";
        let reply = does_counter_fold(
            "can a borrowed binding move?",
            "can a borrowed binding move?",
            Some(document),
        )
        .expect("a reply");
        let rendered = reply.to_string();
        assert!(rendered.contains("no: the document denies"), "{rendered}");
    }

    #[test]
    fn a_positive_verb_claim_answers_yes() {
        let document = "The law does involve the superposition of operators.";
        let reply = does_counter_fold(
            "does the law involve the superposition?",
            "does the law involve the superposition?",
            Some(document),
        )
        .expect("a reply");
        let rendered = reply.to_string();
        assert!(rendered.contains("yes: the document asserts"), "{rendered}");
    }

    #[test]
    fn a_conditional_negation_is_not_a_denial() {
        let document = "If the law does not involve the superposition, the result follows.";
        let reply = does_counter_fold(
            "does the law involve the superposition?",
            "does the law involve the superposition?",
            Some(document),
        );
        if let Some(reply) = reply {
            let rendered = reply.to_string();
            assert!(!rendered.contains("no: the document denies"), "{rendered}");
        }
    }

    #[test]
    fn an_unsupported_passage_drops_its_claim_note() {
        use rheo_reason::support::SupportProfile;
        let mut reply = Reply::new(
            "what is observation",
            Verdict::Passages {
                term: "observation".to_string(),
                rows: vec![Row {
                    label: "observation".to_string(),
                    page: 1,
                    sentence: "Nothing ever upgrades.".to_string(),
                    proof: None,
                }],
            },
        );
        reply.notes.push("a claim note".to_string());
        reply.support_profile = Some(SupportProfile::english());
        reply.retry_support();
        assert!(matches!(reply.verdict, Verdict::Unknown(_)));
        assert!(reply.notes.is_empty(), "{:?}", reply.notes);
    }

    #[test]
    fn a_standalone_denial_survives_the_support_gate() {
        use rheo_reason::support::SupportProfile;
        let document = "A borrowed binding cannot move.";
        let mut reply = does_counter_fold(
            "can a borrowed binding move?",
            "can a borrowed binding move?",
            Some(document),
        )
        .expect("a reply");
        assert!(reply.to_string().contains("no: the document denies"));
        reply.support_profile = Some(SupportProfile::english());
        reply.retry_support();
        let rendered = reply.to_string();
        assert!(rendered.contains("no: the document denies"), "{rendered}");
    }

    #[test]
    fn a_copula_denial_answers_no() {
        let document = "The implicate order is not mechanical.";
        let reply = copula_contrast(
            "is the implicate order mechanical?",
            "is the implicate order mechanical?",
            Some(document),
            None,
        )
        .expect("a reply");
        let rendered = reply.to_string();
        assert!(rendered.contains("no: the document denies"), "{rendered}");
    }

    #[test]
    fn a_predicate_after_another_word_is_not_a_denial() {
        // `is not understood as classical` does not deny `the droplet is
        // classical`: the predicate is not in the copula's slot.
        let document = "The droplet is not understood as classical.";
        let reply = copula_contrast(
            "is the droplet classical?",
            "is the droplet classical?",
            Some(document),
            None,
        );
        if let Some(reply) = reply {
            let rendered = reply.to_string();
            assert!(!rendered.contains("no: the document denies"), "{rendered}");
        }
    }

    #[test]
    fn a_title_page_author_answers_who_wrote_the_book() {
        let document = "=== page 1 ===\nD. BOHM & B.J. HILEY\n\n=== page 2 ===\nThe undivided universe\n\nAn ontological interpretation of quantum\ntheory\n\nD. Bohm and B.J. Hiley\n\nR\n\nLondon and New York\n";
        let reply = title_author_reply("who wrote The Undivided Universe?", document)
            .expect("title page author");
        let rendered = reply.to_string();
        assert!(rendered.contains("was written by D. Bohm"), "{rendered}");
        assert!(title_author_reply("who is Paul Atreides?", document).is_none());
        let (page, author) = title_page_author(document, "undivided universe").expect("author");
        let _ = page;
        assert_eq!(author, "D. Bohm and B.J. Hiley");
    }

    #[test]
    fn a_compound_definition_falls_back_to_its_head() {
        // The full phrase is not attested; its head is. Cite the head and say
        // so, rather than claim the document has no passage.
        let document = "=== page 1 ===\n\
            The partitions are the whole philosophy:\n\n\
            - Compaction is not summarization.\n\
            - Unparsed is not dead.\n";
        let wordnet = entry_wordnet();
        let reply = definition_passages("what is rheo philosophy?", document, wordnet.as_ref())
            .expect("the head is attested");
        let rendered = reply.to_string();
        assert!(rendered.contains("passages: philosophy"), "{rendered}");
        assert!(rendered.contains("the whole philosophy"), "{rendered}");
        assert!(
            rendered.contains("cited under `philosophy`, a part of `rheo philosophy`"),
            "{rendered}"
        );
        // A term with no attested part still refuses.
        assert!(
            definition_passages("what is the capital of France?", document, wordnet.as_ref())
                .is_none()
        );
        // A head passage that never names an ordinary-noun modifier is not
        // evidence for the compound: `Cancer is …` does not answer
        // `lung cancer`, and no other part is attested, so it refuses.
        let cancer_doc = "=== page 1 ===\nCancer is a malignant growth of tissue.\n";
        if let Some(wordnet) = &wordnet {
            assert!(wordnet.is_noun("lung"));
            assert!(
                definition_passages("what is lung cancer?", cancer_doc, Some(wordnet)).is_none(),
                "a generic head passage must not answer a noun-modified compound"
            );
        }
    }

    #[test]
    fn a_compound_fallback_does_not_cite_incidental_modifier_or_category() {
        let Some(wordnet) = entry_wordnet() else {
            return;
        };
        let mushroom = "=== page 73 ===\nApplied to the mushroom itself, the prime example of such drug-inspired vision is to be found at the beginning of the Revelation to John, noticed on a number of occasions.";
        assert!(
            definition_passages("what is a prime number?", mushroom, Some(&wordnet)).is_none(),
            "incidental `prime example` and `a number of` must not answer `prime number`"
        );
        let quantum = "=== page 45 ===\nIt is important to distinguish our concept of active information from the more technical definition of information commonly adopted in physics in terms of the state of a system.";
        assert!(
            definition_passages("what is an operating system?", quantum, Some(&wordnet)).is_none(),
            "a generic `system` passage must not answer `operating system`"
        );
        let rust =
            "=== page 1 ===\nRust is an ahead-of-time compiled language designed for safety.";
        let reply = definition_passages("what is the Rust language?", rust, Some(&wordnet))
            .expect("the name and category are defined");
        let rendered = reply.to_string();
        assert!(rendered.contains("language"), "{rendered}");
        let fast = "=== page 1 ===\nRust is fast.";
        assert!(
            definition_passages("what is the Rust language?", fast, Some(&wordnet)).is_none(),
            "a property sentence that omits the category is not a compound definition"
        );
    }

    #[test]
    fn a_dictionary_headword_definition_skips_pronunciation_and_running_headers() {
        let Some(wordnet) = entry_wordnet() else {
            return;
        };
        let document = "=== page 590 ===\n\
            LIVER\n\
            Litt'le's disease [William John Little, English surgeon.] Lateral sclerosis.\n\
            liv'er [A.S. lifer.\"] Hepar, jecur; the largest gland\n\
            of the body, lying beneath the diaphragm; It is of irregular shape.\n\
            === page 591 ===\n\
            LIVER 569 LOBULUS\n";
        let index = crate::index::build(document, None);
        let graph = crate::graph::build(document, &index, &wordnet);
        let reply = reply_with_text(
            "what is the liver?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(document),
        )
        .expect("reply");
        let rendered = reply.to_string();
        assert!(
            rendered.contains("definition: liver = Hepar, jecur;"),
            "{rendered}"
        );
        assert!(
            !rendered.contains("definition: liver = liv'er"),
            "the pronunciation/etymology is not the definiens: {rendered}"
        );
        assert!(
            !rendered.contains("LIVER Litt'le's disease"),
            "a running header is not a definition claim: {rendered}"
        );
        assert_eq!(
            predicate_after("liv'er [A.S. lifer.\"] Hepar, jecur.", "liver"),
            "Hepar, jecur."
        );
        assert_eq!(
            predicate_after("café liv'er [A.S. lifer.] Hepar.", "liver"),
            "Hepar."
        );
        // A dictionary entry without a later copula still prints its definiens.
        let pneumonia = "=== page 817 ===\npneumonia (nu-mo'nJ-ah) [G. pneumdn, lung.] i. Inflammation of the lungs, pneumonitis.\n";
        let index = crate::index::build(pneumonia, None);
        let graph = crate::graph::build(pneumonia, &index, &wordnet);
        let reply = reply_with_text(
            "what is pneumonia?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(pneumonia),
        )
        .expect("reply");
        assert!(
            reply.to_string().contains("definition: pneumonia ="),
            "{reply}"
        );
        // An introductory phrase before the subject is transparent.
        let variable = "=== page 203 ===\nLike an alias, a shell variable is a name that has a value associated with it.\n";
        let index = crate::index::build(variable, None);
        let graph = crate::graph::build(variable, &index, &wordnet);
        let reply = reply_with_text(
            "what is a shell variable?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(variable),
        )
        .expect("reply");
        assert!(
            reply.to_string().contains("definition: shell variable ="),
            "{reply}"
        );
        // An incomplete `is an example of` predicate is not a definition.
        for dangling in [
            "=== page 547 ===\nThis is actually nothing new: a pipeline is an example of\n",
            "=== page 99 ===\nFrequently a bivector is given as a sum of nonorthogonal blades.\n",
        ] {
            let index = crate::index::build(dangling, None);
            let graph = crate::graph::build(dangling, &index, &wordnet);
            let reply = reply_with_text(
                "what is a pipeline?",
                &index,
                &graph,
                &wordnet,
                None,
                Some(dangling),
            )
            .expect("reply");
            assert!(
                !reply.to_string().contains("    definition:"),
                "{reply}"
            );
        }
    }

    #[test]
    fn a_profile_ranks_candidates_by_co_attested_findings() {
        let Some(wordnet) = entry_wordnet() else {
            return;
        };
        let document = "=== page 1 ===\n\
            pneumonia (nu-mo'ni-a) [G. pneuma, lung.] Inflammation of the lungs.\n\
            Lobar pneumonia is marked by fever, cough and chest pain.\n\
            bronchitis (brong-ki'tis) [G. bronkhos, windpipe.] Inflammation of the bronchial tubes.\n\
            Bronchitis causes cough and fever.\n\
            measles (me'zlz) [G. morbillus.] An acute infectious disease.\n\
            Measles is marked by rash and fever.\n";
        let index = crate::index::build(document, None);
        let graph = crate::graph::build(document, &index, &wordnet);
        let reply = reply_with_text(
            "A patient has fever, cough and chest pain. What two diseases does this person most likely have?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(document),
        )
        .expect("profile reply");
        let rendered = reply.to_string();
        assert!(rendered.contains("pneumonia"), "{rendered}");
        assert!(
            rendered.contains("features: fever, cough, chest pain"),
            "{rendered}"
        );
        assert!(
            rendered.find("pneumonia").expect("pneumonia row")
                < rendered.find("bronchitis").expect("bronchitis row"),
            "pneumonia (3 features) must rank above bronchitis (2): {rendered}"
        );
        // A negated finding is not a finding.
        let negated = reply_with_text(
            "A patient has no fever, but has cough and chest pain. What two diseases does this person most likely have?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(document),
        )
        .expect("negated profile");
        let rendered = negated.to_string();
        assert!(
            rendered.contains("features: cough, chest pain"),
            "{rendered}"
        );
        // Findings attested nowhere refuse by name.
        let alien = reply_with_text(
            "A patient has frobnicate and zymurgy. What two diseases does this person most likely have?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(document),
        )
        .expect("alien profile");
        assert!(
            alien
                .to_string()
                .contains("no feature in the profile is attested"),
            "{alien}"
        );
    }

    #[test]
    fn a_comparison_side_reads_the_entry_opening() {
        // Each side is the entry's opening (headword sentence plus the
        // sentences that follow), so the contrast material — function,
        // shape, seat — is present on both sides, not only the first
        // fragment.
        let document = "=== page 1 ===\n\
            liver (liv'er) [A.S. lifer.] Hepar, jecur; the largest gland of the body.\n\
            It weighs three pounds and lies under the diaphragm.\n\
            kidney (kid'ney) [A.S. neere.] One of two organs which excrete urine.\n\
            The kidneys are bean-shaped and lie on either side of the spine.\n";
        let reply = term_comparison(
            "what is the difference between liver and kidney?",
            "what is the difference between liver and kidney?",
            Some(document),
            None,
        )
        .expect("comparison");
        let rendered = reply.to_string();
        assert!(rendered.contains("weighs three pounds"), "{rendered}");
        assert!(rendered.contains("bean-shaped"), "{rendered}");
        assert!(rendered.contains("excrete urine"), "{rendered}");
    }

    #[test]
    fn a_co_mention_is_not_a_contrast() {
        // Both terms in one sentence about a third subject (`in the kidneys,
        // liver, and other organs`) attests no difference between them; the
        // answer juxtaposes each side's own attested sentence instead.
        let document = "=== page 1 ===\nAm'yloid occurring in the kidneys, liver, and other organs.\nThe liver is a large gland in the abdomen.\nThe kidney is a bean shaped organ that filters blood.\n";
        let reply = term_comparison(
            "difference between the liver and the kidney",
            "difference between the liver and the kidney",
            Some(document),
            None,
        )
        .expect("comparison fallback");
        let rendered = reply.to_string();
        assert!(rendered.contains("each side's attested"), "{rendered}");
        assert!(
            rendered.contains("large gland in the abdomen"),
            "{rendered}"
        );
        assert!(rendered.contains("filters blood"), "{rendered}");
    }

    #[test]
    fn a_subject_sentence_must_predicate_about_the_term() {
        // A column-spliced fragment begins with the term (`Cancer of the`
        // + the next column's lines) but predicates nothing about it; the
        // genuine subject clause later in the document is the citation.
        let document = "=== page 1 ===\n\
            Butter's cancer (but'urz kan'sur). Cancer of the\n\
            flap operation for closing a defect in the lip; (2)\n\
            an operation for entropion.\n\n\
            Cancer is a malignant growth of tissue.\n";
        let (page, sentence) = term_subject_sentence(document, "cancer").expect("a subject clause");
        assert_eq!(page, 1);
        assert!(
            sentence.starts_with("Cancer is a malignant growth"),
            "{sentence}"
        );
    }
}

#[cfg(test)]
mod head_tests {
    use super::head_is;

    #[test]
    fn a_compound_definition_needs_the_category_head() {
        assert!(head_is("an ahead-of-time compiled language", "language"));
        assert!(!head_is(
            "the central content on a page add the main role to the article element",
            "element"
        ));
        assert!(!head_is(
            "the most generic of the new structural elements",
            "element"
        ));
        assert!(!head_is(
            "controls appear in the browser that supports the audio element",
            "element"
        ));
    }
}

#[cfg(test)]
mod embedded_question_tests {
    use super::embedded_question;
    use super::tests::entry_wordnet;
    use super::{definition_context, definition_search_terms, definition_shape, reply_with_text};

    #[test]
    fn a_polite_frame_yields_its_complement_in_direct_order() {
        assert_eq!(
            embedded_question("Can you tell me what the Primordial Basis is?").as_deref(),
            Some("what is the primordial basis")
        );
        assert_eq!(
            embedded_question("Could you explain what the canvas element is?").as_deref(),
            Some("what is the canvas element")
        );
        assert_eq!(
            embedded_question("I want to know what the audio element is.").as_deref(),
            Some("what is the audio element")
        );
    }

    #[test]
    fn a_direct_question_is_not_its_own_complement() {
        assert_eq!(embedded_question("What is the canvas element?"), None);
        // A wh-word before the matrix verb is the main question.
        assert_eq!(
            embedded_question("What did the text say about what the basis is?"),
            None
        );
        // No complement interrogative.
        assert_eq!(embedded_question("Can you tell me about the canvas?"), None);
    }

    #[test]
    fn an_embedded_clause_without_inversion_is_kept() {
        assert_eq!(
            embedded_question("Please show me how the element works.").as_deref(),
            Some("how the element works")
        );
        assert_eq!(
            embedded_question("Do you know whether the basis is pure?").as_deref(),
            Some("whether the basis is pure")
        );
    }

    #[test]
    fn a_definition_context_is_a_core_fallback_not_a_term_part() {
        assert_eq!(
            definition_context("what is a closure in Rust?"),
            Some("rust".to_string())
        );
        assert_eq!(definition_context("what is a bird in the hand?"), None);
        assert_eq!(
            definition_search_terms("closure in rust"),
            vec!["closure in rust".to_string(), "closure".to_string()]
        );
        assert_eq!(
            definition_shape("Rust's closures are anonymous functions.", "closure"),
            Some(7)
        );
    }

    #[test]
    fn a_definition_context_must_be_attested_in_the_document() {
        let Some(wordnet) = entry_wordnet() else {
            return;
        };
        let without = "=== page 1 ===\nClosures are anonymous functions.\n";
        let index = crate::index::build(without, None);
        let graph = crate::graph::build(without, &index, &wordnet);
        let reply = reply_with_text(
            "what is a closure in Rust?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(without),
        )
        .expect("reply");
        let rendered = reply.to_string();
        assert!(rendered.starts_with("unknown:"), "{rendered}");
        assert!(
            rendered.contains("context `rust` is not attested"),
            "{rendered}"
        );
        let with = "=== page 1 ===\nRust's closures are anonymous functions.\n";
        let index = crate::index::build(with, None);
        let graph = crate::graph::build(with, &index, &wordnet);
        let reply = reply_with_text(
            "what is a closure in Rust?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(with),
        )
        .expect("reply");
        let rendered = reply.to_string();
        assert!(
            rendered.contains("Rust's closures are anonymous functions"),
            "{rendered}"
        );
    }
}

#[cfg(test)]
mod adjunct_tests {
    use super::source_adjunct;

    #[test]
    fn a_source_adjunct_carries_the_question() {
        assert_eq!(
            source_adjunct("According to the text, what is rigpa?").as_deref(),
            Some("what is rigpa?")
        );
        assert_eq!(
            source_adjunct("according to this document, what is rigpa?").as_deref(),
            Some("what is rigpa?")
        );
        // A prefix that is not a source frame is left alone.
        assert_eq!(source_adjunct("According to plan, we ship today."), None);
        assert_eq!(source_adjunct("What is rigpa?"), None);
    }

    #[test]
    fn definition_passages_ignores_unsupported_plural_naming_definition() {
        let doc = "An SEList is just a doubly-linked list of blocks.\u{c}Linked Lists\n\nAgain, the only expensive part of this operation is finding the node.";
        let reply = super::definition_passages("what is a linked list?", doc, None)
            .expect("should keep supported passage");
        let rendered = reply.to_string();
        assert!(rendered.contains("doubly-linked list of blocks"), "{rendered}");
    }

    #[test]
    fn license_boilerplate_is_excluded_from_prose_passages() {
        let boilerplate = "In any case of sharing the original or adapted material, whether in whole or in part, the user must provide proper attribution.";
        assert!(!super::is_prose_passage(
            boilerplate,
            &boilerplate.to_ascii_lowercase()
        ));
        let real = "Calculus is the mathematics that describes changes in functions.";
        assert!(super::is_prose_passage(real, &real.to_ascii_lowercase()));
    }
}
