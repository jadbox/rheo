//! Query compiler over a discovered document graph.
//!
//! Supported fragment: who/whom, did, and, first (reserved), definitions.
//! Everything else refuses. Answers carry page, quote, roles, and proof rows.

use crate::graph::{EventRow, GraphReport};
use crate::index::IndexReport;
use crate::reader::{stopword, tokenize};
use crate::wordnet::WordNet;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Clause {
    kind: String,
    kind_position: usize,
    entity: Option<(String, usize)>,
    by: Option<usize>,
    passive: bool,
}

pub fn ask(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<String, String> {
    if let Some(entity) = unknown_entity(question, index, graph, wordnet) {
        return Err(format!("unknown entity `{entity}`"));
    }
    let lower = question.to_lowercase();
    let question_tokens = tokenize(&lower);
    if lower.starts_with("did ")
        || lower.starts_with("does ")
        || lower.starts_with("do ")
        || lower.starts_with("was ")
        || lower.starts_with("were ")
        || lower.starts_with("is ")
        || lower.starts_with("are ")
    {
        return yes_no(question, index, graph, wordnet);
    }
    if lower.contains(" first") {
        return first(question, index, graph, wordnet);
    }
    if lower.starts_with("what is ") || lower.starts_with("what are ") {
        return what_is(question, graph);
    }
    if lower.contains("how many")
        || question_tokens
            .iter()
            .any(|token| matches!(token.as_str(), "most" | "least"))
    {
        return aggregate(question, index, graph, wordnet);
    }
    let clauses = lower.split(" and ").collect::<Vec<_>>();
    let mut compiled = Vec::new();
    for clause in &clauses {
        compiled.push(compile(clause, index, graph, wordnet)?);
    }
    let mut sets = Vec::new();
    let mut rows: Vec<(EventRow, &'static str, String)> = Vec::new();
    for clause in &compiled {
        let selected = select(graph, clause);
        if selected.is_empty() {
            return Ok(format!(
                "unknown: no attested {} event{}",
                clause.kind,
                clause
                    .entity
                    .as_ref()
                    .map(|(id, _)| format!(" for {id}"))
                    .unwrap_or_default()
            ));
        }
        let mut set = BTreeSet::new();
        for event in &selected {
            if let Some(entity) = event.roles.get(role(clause)) {
                set.insert(entity.clone());
                rows.push(((*event).clone(), role(clause), entity.clone()));
            }
        }
        sets.push(set);
    }
    let mut intersection = sets[0].clone();
    for set in sets.iter().skip(1) {
        intersection = intersection.intersection(set).cloned().collect();
    }
    let mut output = String::new();
    output.push_str(&format!("question: {question}\n"));
    output.push_str(&format!(
        "plan: {}\n\n",
        compiled
            .iter()
            .map(|clause| clause.kind.as_str())
            .collect::<Vec<_>>()
            .join(" + ")
    ));
    let mut seen = BTreeSet::new();
    for (event, role, entity) in &rows {
        if !intersection.contains(entity) && compiled.len() > 1 {
            continue;
        }
        let key = (entity.clone(), event.page, event.sentence.clone());
        if !seen.insert(key) {
            continue;
        }
        output.push_str(&format!(
            "  - {} — p{} — \"{}\" [{}]\n",
            display(index, entity),
            event.page,
            event.sentence.replace(['\t', '\n'], " "),
            event
                .roles
                .iter()
                .map(|(role, entity)| format!("{role}={}", display(index, entity)))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        output.push_str(&format!(
            "    proof: {}({}), event_page({}, {}), event_quote({}, \"{}\"), {}({}, {})\n",
            event.kind,
            event.id,
            event.id,
            event.page,
            event.id,
            event
                .sentence
                .replace(['\t', '\n'], " ")
                .replace('"', "\\\""),
            role,
            event.id,
            entity
        ));
    }
    if compiled.len() > 1 {
        output.push_str(&format!(
            "\nin both: {}\n",
            intersection
                .into_iter()
                .map(|id| display(index, &id))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Ok(output)
}

fn yes_no(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<String, String> {
    let tokens = tokenize(&question.to_lowercase());
    let _ = entity_match(&tokens, &aliases(index))?;
    let entities = find_entities(&tokens, &aliases(index));
    let Some((_, kind)) = kind_of_question(&tokens, graph, wordnet) else {
        return Ok(format!(
            "unknown: no attested {} event",
            unknown_word(&tokens, wordnet)
        ));
    };
    if entities.is_empty() {
        return Ok(format!(
            "unknown: no recognized entity in the question for {kind}"
        ));
    }
    for event in graph.admitted().filter(|event| event.kind == kind) {
        if entities
            .iter()
            .all(|entity| event.roles.values().any(|value| value == entity))
        {
            return Ok(format!(
                "yes: {kind} — p{} — \"{}\"\n  proof: {}\n  roles: {}\n",
                event.page,
                event.sentence.replace(['\t', '\n'], " "),
                event.id,
                event
                    .roles
                    .iter()
                    .map(|(role, entity)| format!("{role}={}", display(index, entity)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    Ok(format!(
        "unknown: no attested {kind} event with {}\n",
        entities
            .iter()
            .map(|id| display(index, id))
            .collect::<Vec<_>>()
            .join(" and ")
    ))
}

fn first(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<String, String> {
    let tokens = tokenize(&question.to_lowercase());
    let Some((_, kind)) = kind_of_question(&tokens, graph, wordnet) else {
        return Ok(format!(
            "unknown: no attested {} event",
            unknown_word(&tokens, wordnet)
        ));
    };
    let passive = tokens.iter().any(|token| {
        matches!(
            token.as_str(),
            "was" | "were" | "is" | "are" | "been" | "being"
        )
    });
    let entity = entity_match(&tokens, &aliases(index))?;
    let by = tokens.iter().position(|token| token == "by");
    let clause = Clause {
        kind: kind.clone(),
        kind_position: tokens.len(),
        entity,
        by,
        passive,
    };
    let role = role(&clause);
    let mut events: Vec<&EventRow> = select(graph, &clause);
    events.sort_by_key(|event| event.page);
    let Some(min) = events.first().map(|event| event.page) else {
        return Ok(format!("unknown: no attested {kind} event"));
    };
    let winners: Vec<&EventRow> = events
        .into_iter()
        .filter(|event| event.page == min)
        .collect();
    let mut output = format!("question: {question}\nfirst: p{min}\n");
    for event in winners {
        if let Some(entity) = event.roles.get(role) {
            output.push_str(&format!(
                "  - {} — p{} — \"{}\"\n    proof: {}\n",
                display(index, entity),
                event.page,
                event.sentence.replace(['\t', '\n'], " "),
                event.id
            ));
        }
    }
    Ok(output)
}

fn what_is(question: &str, graph: &GraphReport) -> Result<String, String> {
    let lower = question.to_lowercase();
    let term = lower
        .strip_prefix("what is ")
        .or_else(|| lower.strip_prefix("what are "))
        .unwrap_or_default()
        .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != ' ')
        .trim();
    if term.is_empty() {
        return Ok("unknown: empty term".to_string());
    }
    let mut output = format!("question: {question}\n");
    let mut found = false;
    for claim in graph
        .claims
        .iter()
        .filter(|claim| claim.pattern == "definition")
    {
        if claim.subject.to_lowercase().contains(term) || claim.object.to_lowercase().contains(term)
        {
            found = true;
            output.push_str(&format!(
                "  - p{} — \"{}\"\n    {}: {} = {}\n",
                claim.page,
                claim.sentence.replace(['\t', '\n'], " "),
                claim.pattern,
                claim.subject,
                claim.object
            ));
        }
    }
    if found {
        Ok(output)
    } else {
        Ok(format!("unknown: no definition for `{term}`\n"))
    }
}

fn find_entities(tokens: &[String], aliases: &[(String, Vec<String>)]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for index in 0..tokens.len() {
        for (id, alias) in aliases {
            if tokens[index..].starts_with(alias) {
                out.insert(id.clone());
            }
        }
    }
    out
}

fn aggregate(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<String, String> {
    let lower = question.to_lowercase();
    let tokens = tokenize(&lower);
    let aliases = aliases(index);
    let entity = entity_match(&tokens, &aliases)?;
    let by = tokens.iter().position(|token| token == "by");
    let passive = tokens.iter().any(|token| {
        matches!(
            token.as_str(),
            "was" | "were" | "is" | "are" | "been" | "being"
        )
    });
    let Some((kind_position, kind)) = kind_of_question(&tokens, graph, wordnet) else {
        let word = unknown_word(&tokens, wordnet);
        return Ok(format!("unknown: no attested {word} event"));
    };
    let clause = Clause {
        kind: kind.clone(),
        kind_position,
        entity,
        by,
        passive,
    };
    if tokens.first().is_some_and(|token| token == "what")
        && let Some(split) = tokens
            .iter()
            .position(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))
        && split > 1
    {
        let term = tokens[1..split].join(" ");
        if !index.entities.iter().any(|entity| {
            entity
                .aliases
                .iter()
                .any(|alias| alias.to_lowercase() == term)
        }) {
            return Ok(format!(
                "unknown: no attested {kind} event with theme `{term}`"
            ));
        }
    }
    let selected = select(graph, &clause);
    if selected.is_empty() {
        return Ok(format!("unknown: no attested {kind} event"));
    }
    if lower.contains("how many") {
        let mut output = format!("question: {question}\ncount: {}\n", selected.len());
        for event in &selected {
            output.push_str(&format!(
                "  - {} — p{} — \"{}\"\n",
                event.id,
                event.page,
                event.sentence.replace(['\t', '\n'], " ")
            ));
        }
        return Ok(output);
    }
    let role = role(&clause);
    let mut counts: BTreeMap<String, Vec<&EventRow>> = BTreeMap::new();
    for event in &selected {
        if let Some(entity) = event.roles.get(role) {
            counts.entry(entity.clone()).or_default().push(event);
        }
    }
    if counts.is_empty() {
        return Ok(format!(
            "unknown: no attested {kind} event with a {role} role"
        ));
    }
    let max = if lower.contains(" least ") {
        counts.values().map(Vec::len).min().unwrap_or(0)
    } else {
        counts.values().map(Vec::len).max().unwrap_or(0)
    };
    let winners: Vec<(&String, &Vec<&EventRow>)> = counts
        .iter()
        .filter(|(_, events)| events.len() == max)
        .collect();
    let mut output = format!("question: {question}\ncount: {max}\n");
    let tie = winners.len() > 1;
    for (entity, events) in winners {
        output.push_str(&format!(
            "  - {} — {max} event(s) — p{}\n",
            display(index, entity),
            events.first().map(|event| event.page).unwrap_or(0)
        ));
        for event in events {
            output.push_str(&format!("    proof: {} — p{}\n", event.id, event.page));
        }
    }
    if tie {
        output.push_str("ties: reported, not broken\n");
    }
    Ok(output)
}

fn unknown_entity(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Option<String> {
    let words: Vec<String> = question
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '\'' && ch != '-')
                .to_string()
        })
        .filter(|word| !word.is_empty())
        .collect();
    let alias_words: BTreeSet<String> = aliases(index)
        .into_iter()
        .flat_map(|(_, alias)| alias)
        .collect();
    for (position, word) in words.iter().enumerate() {
        if position == 0 || !word.chars().next().is_some_and(char::is_uppercase) {
            continue;
        }
        let lower = word.to_lowercase();
        if is_question_word(&lower)
            || is_auxiliary(&lower)
            || alias_words.contains(&lower)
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

fn unknown_word(tokens: &[String], wordnet: &WordNet) -> String {
    for token in tokens.iter().rev() {
        if is_question_word(token) || is_auxiliary(token) {
            continue;
        }
        let lemma = wordnet.inflected_lemma(token);
        if wordnet.verb_forms().contains(token) || wordnet.verb_lemmas().contains(&lemma) {
            return lemma;
        }
    }
    tokens
        .iter()
        .find(|token| !is_question_word(token) && !is_auxiliary(token))
        .cloned()
        .unwrap_or_default()
}

fn kind_of_question(
    tokens: &[String],
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Option<(usize, String)> {
    let mut found: Option<(usize, i32, String)> = None;
    for (position, token) in tokens.iter().enumerate() {
        if is_question_word(token) || is_auxiliary(token) {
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
        if position > 0 && is_auxiliary(&tokens[position - 1]) {
            score += 3;
        }
        if token.ends_with("ed") || token.ends_with("ing") {
            score += 2;
        }
        if wordnet.verb_forms().contains(token) {
            score += 1;
        }
        if found.as_ref().is_none_or(|(_, best, _)| score >= *best) {
            found = Some((position, score, lemma));
        }
    }
    found.map(|(position, _, lemma)| (position, lemma))
}

fn compile(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<Clause, String> {
    let tokens = tokenize(question);
    if tokens.is_empty() {
        return Err("empty question".to_string());
    }
    if tokens.iter().any(|token| {
        matches!(
            token.as_str(),
            "not" | "never" | "no" | "without" | "cannot"
        ) || token.contains("n't")
    }) {
        return Err("negation is not supported".to_string());
    }
    let aliases = aliases(index);
    let entity = entity_match(&tokens, &aliases)?;
    let by = tokens.iter().position(|token| token == "by");
    let Some((kind_position, kind)) = kind_of_question(&tokens, graph, wordnet) else {
        let word = unknown_word(&tokens, wordnet);
        return Err(format!("no attested event kind for `{word}`"));
    };
    let passive = tokens[..kind_position].iter().any(|token| {
        matches!(
            token.as_str(),
            "was" | "were" | "is" | "are" | "been" | "being"
        )
    });
    Ok(Clause {
        kind,
        kind_position,
        entity,
        by,
        passive,
    })
}

fn select<'a>(graph: &'a GraphReport, clause: &Clause) -> Vec<&'a EventRow> {
    graph
        .admitted()
        .filter(|event| event.kind == clause.kind)
        .filter(|event| {
            if clause.entity.is_none() && clause.passive {
                let passive_exists = graph
                    .admitted()
                    .any(|other| other.kind == clause.kind && other.voice == "passive");
                if passive_exists && event.voice != "passive" {
                    return false;
                }
            }
            true
        })
        .filter(|event| {
            if let Some((entity, position)) = &clause.entity {
                if let Some(by) = clause.by
                    && by < *position
                {
                    return event.roles.get("agent") == Some(entity);
                }
                if let Some(by) = clause.by
                    && by > *position
                    && by > clause.kind_position
                {
                    return event.roles.get("patient") == Some(entity);
                }
                if *position < clause.kind_position {
                    return event.roles.get("agent") == Some(entity);
                }
                return event.roles.get("patient") == Some(entity);
            }
            true
        })
        .filter(|event| match role(clause) {
            "patient" => event.roles.contains_key("patient"),
            "agent" => event.roles.contains_key("agent"),
            _ => false,
        })
        .collect()
}

fn role(clause: &Clause) -> &'static str {
    if let Some((_, position)) = &clause.entity {
        if let Some(by) = clause.by {
            if by < *position {
                return "patient";
            }
            if by > *position && by > clause.kind_position {
                return "agent";
            }
        }
        if *position < clause.kind_position {
            return "patient";
        }
        return "agent";
    }
    if clause.passive { "patient" } else { "agent" }
}

fn display(index: &IndexReport, id: &str) -> String {
    index
        .entities
        .iter()
        .find(|entity| entity.id == id)
        .map(|entity| entity.display.clone())
        .unwrap_or_else(|| id.to_string())
}

fn aliases(index: &IndexReport) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for entity in index.admitted() {
        let mut surfaces: BTreeSet<String> = entity.aliases.clone();
        surfaces.insert(entity.display.clone());
        surfaces.insert(entity.id.clone());
        for surface in surfaces {
            let tokens = tokenize(&surface);
            if !tokens.is_empty() {
                out.push((entity.id.clone(), tokens));
            }
        }
    }
    out.sort_by_key(|left| std::cmp::Reverse(left.1.len()));
    out
}

fn entity_match(
    tokens: &[String],
    aliases: &[(String, Vec<String>)],
) -> Result<Option<(String, usize)>, String> {
    for index in 0..tokens.len() {
        let mut found = BTreeSet::new();
        for (id, alias) in aliases {
            if tokens[index..].starts_with(alias) {
                found.insert(id.clone());
            }
        }
        if found.len() > 1 {
            return Err(format!(
                "ambiguous entity at `{}`",
                tokens[index..].join(" ")
            ));
        }
        if let Some(id) = found.into_iter().next() {
            return Ok(Some((id, index)));
        }
    }
    Ok(None)
}

fn is_auxiliary(token: &str) -> bool {
    matches!(
        token,
        "is" | "are"
            | "was"
            | "were"
            | "be"
            | "been"
            | "being"
            | "has"
            | "have"
            | "had"
            | "do"
            | "does"
            | "did"
    )
}

fn is_question_word(token: &str) -> bool {
    matches!(
        token,
        "who"
            | "whom"
            | "what"
            | "which"
            | "did"
            | "does"
            | "was"
            | "were"
            | "is"
            | "are"
            | "the"
            | "a"
            | "an"
            | "by"
    )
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
        assert!(result.is_err(), "{result:?}");
    }
}
