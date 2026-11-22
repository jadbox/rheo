//! Query compiler over a discovered document graph.
//!
//! One question, one reply, two projections: the transcript below and the
//! fields the front-end serialises. A number is never a fact — it is a
//! presentation of a count the engine already proved.

pub mod clause;
pub mod numeric;
mod reply;

pub use reply::{Definition, EntityRow, Evidence, Group, Reply, Row, Value, Verdict, Witness};

use crate::graph::{EventRow as AdmittedEvent, GraphReport};
use crate::index::IndexReport;
use crate::reader::tokenize;
use crate::wordnet::WordNet;
use clause::{Selection, Unparsed, aliases, compile, display, find_entities, select};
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
    if let Some(entity) = clause::unknown_entity(question, index, graph, wordnet) {
        return Err(format!("unknown entity `{entity}`"));
    }
    let lower = question.to_lowercase();
    let tokens = tokenize(&lower);
    let reply = match classify(&lower, &tokens) {
        Shape::YesNo => yes_no(question, index, graph, wordnet),
        Shape::First => first(question, index, graph, wordnet),
        Shape::Definition => Ok(Reply::new(question, what_is(question, graph))),
        Shape::Threshold | Shape::Aggregate => aggregate(question, index, graph, wordnet),
        Shape::Intersection => intersection(question, index, graph, wordnet),
    }?;
    Ok(attach_hint(reply, graph))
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
    Definition,
    Aggregate,
    Intersection,
}

fn classify(lower: &str, tokens: &[String]) -> Shape {
    let count = lower.contains("how many");
    // Threshold before yes/no: `did more than N ...` compares a count, it does
    // not match one event. `how many ... more than N` stays a count, because
    // the comparison scopes the group.
    if !count && parse_threshold(tokens).is_some() {
        return Shape::Threshold;
    }
    if ["did ", "does ", "do ", "was ", "were ", "is ", "are "]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
    {
        return Shape::YesNo;
    }
    if lower.contains(" first") {
        return Shape::First;
    }
    if lower.starts_with("what is ") || lower.starts_with("what are ") {
        return Shape::Definition;
    }
    if count
        || tokens
            .iter()
            .any(|token| matches!(token.as_str(), "most" | "least"))
    {
        return Shape::Aggregate;
    }
    Shape::Intersection
}

/// What this document's ledger holds, and what it can be asked. A projection
/// of the same complex: counts and shapes, never prose.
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
) -> Result<Reply, String> {
    let tokens = tokenize(&question.to_lowercase());
    let aliases = aliases(index);
    let _ = clause::entity_match(&tokens, &aliases).map_err(|unparsed| unparsed.to_string())?;
    let entities = find_entities(&tokens, &aliases);
    let Some((_, kind)) = clause::kind_of_question(&tokens, graph, wordnet) else {
        let word = clause::unknown_word(&tokens, wordnet);
        return Ok(Reply::unknown(
            question,
            format!("no attested {word} event"),
        ));
    };
    if entities.is_empty() {
        return Ok(Reply::unknown(
            question,
            format!("no recognized entity in the question for {kind}"),
        ));
    }
    for event in graph.admitted().filter(|event| event.kind == kind) {
        if entities
            .iter()
            .all(|entity| event.roles.values().any(|value| value == entity))
        {
            return Ok(Reply::new(
                question,
                Verdict::Witness(Witness {
                    kind: kind.clone(),
                    page: event.page,
                    sentence: clean(&event.sentence),
                    proof: event.id.clone(),
                    roles: event
                        .roles
                        .iter()
                        .map(|(role, entity)| (role.clone(), display(index, entity)))
                        .collect(),
                }),
            ));
        }
    }
    Ok(Reply::unknown(
        question,
        format!(
            "no attested {kind} event with {}",
            entities
                .iter()
                .map(|id| display(index, id))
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
    let selection =
        compile(question, index, graph, wordnet).map_err(|unparsed| unparsed.to_string())?;
    let mut events = select(graph, &selection);
    events.sort_by_key(|event| event.page);
    let Some(min) = events.first().map(|event| event.page) else {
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

fn what_is(question: &str, graph: &GraphReport) -> Verdict {
    let lower = question.to_lowercase();
    let term = lower
        .strip_prefix("what is ")
        .or_else(|| lower.strip_prefix("what are "))
        .unwrap_or_default()
        .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != ' ')
        .trim();
    // `what is a geocoder` means the term `geocoder`, not `a geocoder`.
    let term = ["a ", "an ", "the "]
        .iter()
        .find_map(|article| term.strip_prefix(article))
        .unwrap_or(term);
    if term.is_empty() {
        return Verdict::Unknown("empty term".to_string());
    }
    let claims = graph
        .claims
        .iter()
        .filter(|claim| claim.pattern == "definition")
        .filter(|claim| {
            // The definiendum, not the definiens: a sentence that merely
            // mentions the term on the right-hand side does not define it.
            claim.subject.to_lowercase().contains(term)
        })
        .map(|claim| Definition {
            page: claim.page,
            sentence: clean(&claim.sentence),
            subject: claim.subject.clone(),
            object: claim.object.clone(),
        })
        .collect::<Vec<_>>();
    if claims.is_empty() {
        return Verdict::Unknown(format!("no definition for `{term}`"));
    }
    Verdict::Definition {
        term: term.to_string(),
        claims,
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
    let selection = match compile(question, index, graph, wordnet) {
        Ok(selection) => selection,
        Err(unparsed) if matches!(unparsed, Unparsed::NoKind(_)) => {
            return Ok(Reply::unknown(question, unparsed.unknown()));
        }
        Err(unparsed) => return Err(unparsed.to_string()),
    };
    let selected = select(graph, &selection);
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
                    page: event.page,
                    quote: clean(&event.sentence),
                    id: Some(event.id.clone()),
                    proof: None,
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

fn intersection(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
) -> Result<Reply, String> {
    let lower = question.to_lowercase();
    let selections = lower
        .split(" and ")
        .map(|clause| compile(clause, index, graph, wordnet))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|unparsed| unparsed.to_string())?;
    let mut sets = Vec::new();
    let mut rows: Vec<(&AdmittedEvent, &'static str, String)> = Vec::new();
    for selection in &selections {
        let selected = select(graph, selection);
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
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (event, role, entity) in &rows {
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
            proof: format!(
                "{}({}), event_page({}, {}), event_quote({}, \"{}\"), {}({}, {})",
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
            ),
        });
    }
    Ok(Reply::new(
        question,
        Verdict::Entities {
            plan: selections
                .iter()
                .map(|selection| selection.kind.clone())
                .collect(),
            rows: out,
            both: multiple.then(|| common.iter().map(|id| display(index, id)).collect()),
        },
    ))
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
            proof: None,
        })
        .collect()
}

fn clean(sentence: &str) -> String {
    sentence.replace(['\t', '\n'], " ")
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
}
