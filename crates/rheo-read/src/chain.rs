//! The definitional chain, one law for two front-ends (P8.00, 2026-12-08).
//!
//! Two stated definitions `A is B` and `B is C` entail `A is C`. The compact
//! projection states this as the Datalog rule `definitional-chain` over the
//! is-a facts the graph derives; the answer path has no WordNet and cannot
//! build that graph, so it supplies the same two-premise facts from the
//! document text. Both call this function: one law, two fact sources — the
//! residual boundary is the fact derivation, never the reasoning.

use rheo_reason::complex::Tier;
use rheo_reason::field::{Cell, CellSpan, Field};
use rheo_reason::field_views::FieldProjection;

/// One stated definition with its provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    pub subject: String,
    pub object: String,
    pub page: usize,
    pub sentence: String,
}

/// A chain through one middle term, both premises carried for citation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    pub middle: String,
    pub first: Definition,
    pub second: Definition,
}

/// The document's unguarded `X is Y` pairs as chain facts: the answer-path
/// front-end. The compact projection supplies the same facts from its is-a
/// graph atoms; the law below is the one both use.
/// The one derivation both front-ends share: sentences in, definitions
/// out. The text front-end feeds the reader's sentences; the graph
/// front-end feeds its admitted claims' sentences. Everything downstream
/// (constructor guards, normal key, fixed-point) is already common.
pub fn definitions_from_sentences(
    sentences: impl IntoIterator<Item = (usize, String)>,
) -> Vec<Definition> {
    let mut facts = Vec::new();
    for (page, sentence) in sentences {
        if rheo_reason::spec::split_condition(&sentence).is_some() {
            continue;
        }
        let body = sentence
            .trim()
            .trim_start_matches(['>', '-', '*', ' '])
            .trim_end_matches('.');
        // A universal negative is a different fact (`No X are Y`),
        // never a positive definition of `no X`.
        let lowered = body.to_ascii_lowercase();
        if lowered.starts_with("no ")
            || lowered.starts_with("not ")
            || lowered.starts_with("never ")
        {
            continue;
        }
        let Some((left, right)) = body.split_once(" is ").or_else(|| body.split_once(" are "))
        else {
            continue;
        };
        if let Some(definition) = Definition::new(left, right, page, &sentence) {
            facts.push(definition);
        }
    }
    facts
}

pub fn facts_from_text(document: &str) -> Vec<Definition> {
    let sentences = crate::reader::pages(document).into_iter().flat_map(|page| {
        let number = page.number;
        crate::reader::sentences(&page.text)
            .into_iter()
            .map(move |sentence| (number, sentence))
    });
    definitions_from_sentences(sentences)
}

/// The graph's admitted copula claims as chain facts: the compact
/// projection's front-end. Every `state`/`definition`/`property` claim whose
/// subject and object are words becomes one fact, so the same `Chain` law
/// below answers from the ledger exactly as it does from text.
pub fn facts_from_graph(graph: &crate::graph::GraphReport) -> Vec<Definition> {
    // The claims' own sentences through the same derivation; the graph's
    // subject/object fields are its projection, not a second source.
    let sentences = graph
        .claims
        .iter()
        .filter(|claim| claim.status == "admitted" && (claim.verb == "is" || claim.verb == "are"))
        .map(|claim| (claim.page, claim.sentence.clone()));
    let mut facts = definitions_from_sentences(sentences);
    facts.dedup_by(|a, b| a.subject == b.subject && a.object == b.object && a.page == b.page);
    facts
}

/// The comparison key for a class term: lowercase, articles/quantifiers
/// dropped, and a plural `-s` singularised. The graph front-end already
/// strips articles and lemmatises while text does not, so the law compares
/// keys — the cited sentence keeps its own spelling.
pub fn key(term: &str) -> String {
    let mut text = term.trim().to_ascii_lowercase();
    loop {
        let stripped = [
            "a ", "an ", "the ", "every ", "each ", "all ", "some ", "no ", "any ", "this ",
            "that ",
        ]
        .iter()
        .find_map(|prefix| text.strip_prefix(prefix));
        match stripped {
            Some(rest) => text = rest.trim_start().to_string(),
            None => break,
        }
    }
    if text.ends_with("ies") && text.len() > 4 {
        text = format!("{}y", &text[..text.len() - 3]);
    } else if text.ends_with('s') && !text.ends_with("ss") && text.len() > 3 {
        text.truncate(text.len() - 1);
    }
    text
}

/// One stated possession (`B has P`) with its provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HasFact {
    pub subject: String,
    pub property: String,
    pub page: usize,
    pub sentence: String,
}

impl Definition {
    /// The one construction both front-ends use: a positive, unguarded,
    /// non-empty class statement. A negated sentence (`No …`) is a
    /// different fact kind and never becomes a positive definition,
    /// whichever front-end read it.
    pub fn new(subject: &str, object: &str, page: usize, sentence: &str) -> Option<Self> {
        let flat = |text: &str| {
            text.trim()
                .trim_matches(|ch: char| ch == '.' || ch == ',' || ch == ';' || ch == ':')
                .to_ascii_lowercase()
        };
        let lowered = sentence.trim().to_ascii_lowercase();
        if lowered.starts_with("no ")
            || lowered.starts_with("not ")
            || lowered.starts_with("never ")
        {
            return None;
        }
        let (subject, object) = (flat(subject), flat(object));
        if subject.is_empty()
            || object.is_empty()
            || object.contains(" not ")
            || object.starts_with("not ")
            || subject.len() > 60
        {
            None
        } else {
            Some(Self {
                subject,
                object,
                page,
                sentence: sentence.trim().to_string(),
            })
        }
    }
}

/// A derived `Is` with its proof: every definition used, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedIs {
    pub steps: Vec<Definition>,
}

/// The transitive closure over `Is` facts: `A is B`, `B is C`, `C is D`
/// derives `A is D` with all three premises. One fixed-point; the two-hop
/// `definitional_chain` is its depth-2 special case.
pub fn derive_is(definitions: &[Definition], subject: &str, predicate: &str) -> Option<DerivedIs> {
    let subject_key = key(subject);
    let predicate_key = key(predicate);
    let mut closure: Vec<(String, Vec<Definition>)> = definitions
        .iter()
        .filter(|definition| key(&definition.subject) == subject_key)
        .map(|definition| (key(&definition.object), vec![definition.clone()]))
        .collect();
    loop {
        if let Some((_, proof)) = closure.iter().find(|(object, _)| object == &predicate_key) {
            return Some(DerivedIs {
                steps: proof.clone(),
            });
        }
        let mut grown = false;
        for definition in definitions {
            let from = key(&definition.subject);
            let to = key(&definition.object);
            if closure.iter().any(|(object, _)| object == &to) {
                continue;
            }
            if let Some((_, proof)) = closure.iter().find(|(object, _)| *object == from) {
                let mut proof = proof.clone();
                proof.push(definition.clone());
                closure.push((to, proof));
                grown = true;
            }
        }
        if !grown {
            return None;
        }
    }
}

/// A derived possession with its proof: every sentence the derivation used,
/// in order, so an answer can cite the whole chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedHas {
    pub steps: Vec<String>,
    pub pages: Vec<usize>,
}

/// The Horn fixed-point over definitions and possessions: `Is` facts close
/// transitively (`A is B`, `B is C` ⇒ `A is C`) and each `Is` fact inherits
/// every possession of its object. One engine serves single-step and
/// multi-step inheritance alike; the proof carries every premise used.
pub fn derive_has(
    definitions: &[Definition],
    possessions: &[HasFact],
    subject: &str,
    property: &str,
) -> Option<DerivedHas> {
    let subject_key = key(subject);
    let property_key = key(property);
    // Seed with direct definitions of the subject, then close transitively.
    let mut closure: Vec<(String, Vec<(usize, String)>)> = definitions
        .iter()
        .filter(|definition| key(&definition.subject) == subject_key)
        .map(|definition| {
            (
                key(&definition.object),
                vec![(definition.page, definition.sentence.clone())],
            )
        })
        .collect();
    loop {
        let mut grown = false;
        for definition in definitions {
            let from = key(&definition.subject);
            let to = key(&definition.object);
            if closure.iter().any(|(object, _)| object == &to) {
                continue;
            }
            if let Some((_, proof)) = closure.iter().find(|(object, _)| object == &from) {
                let mut proof = proof.clone();
                proof.push((definition.page, definition.sentence.clone()));
                closure.push((to, proof));
                grown = true;
            }
        }
        if !grown {
            break;
        }
    }
    for (class_key, proof) in &closure {
        if let Some(has) = possessions
            .iter()
            .find(|fact| key(&fact.subject) == *class_key && key(&fact.property) == property_key)
        {
            let mut steps: Vec<(usize, String)> = proof.clone();
            steps.push((has.page, has.sentence.clone()));
            return Some(DerivedHas {
                pages: steps.iter().map(|(page, _)| *page).collect(),
                steps: steps.into_iter().map(|(_, sentence)| sentence).collect(),
            });
        }
    }
    None
}

/// Property inheritance: a class definition plus a class possession.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inheritance {
    pub class: Definition,
    pub has: HasFact,
}

/// The document's unguarded `X has/have/had Y` statements.
/// The one possession derivation both front-ends share, like definitions.
pub fn possessions_from_sentences(
    sentences: impl IntoIterator<Item = (usize, String)>,
) -> Vec<HasFact> {
    let flat = |text: &str| {
        text.trim()
            .trim_matches(|ch: char| ch == '.' || ch == ',' || ch == ';' || ch == ':')
            .to_ascii_lowercase()
    };
    let mut facts = Vec::new();
    for (page, sentence) in sentences {
        if rheo_reason::spec::split_condition(&sentence).is_some() {
            continue;
        }
        let body = sentence
            .trim()
            .trim_start_matches(['>', '-', '*', ' '])
            .trim_end_matches('.');
        let Some((left, right)) = body
            .split_once(" has ")
            .or_else(|| body.split_once(" have "))
            .or_else(|| body.split_once(" had "))
        else {
            continue;
        };
        let (left, right) = (flat(left), flat(right));
        if left.is_empty()
            || right.is_empty()
            || right.contains(" not ")
            || right.starts_with("not ")
        {
            continue;
        }
        facts.push(HasFact {
            subject: left,
            property: right,
            page,
            sentence: sentence.trim().to_string(),
        });
    }
    facts
}

pub fn has_facts_from_text(document: &str) -> Vec<HasFact> {
    let sentences = crate::reader::pages(document).into_iter().flat_map(|page| {
        let number = page.number;
        crate::reader::sentences(&page.text)
            .into_iter()
            .map(move |sentence| (number, sentence))
    });
    possessions_from_sentences(sentences)
}

/// Possessions from the graph ledger's admitted claims, through the same
/// derivation as the text front-end.
pub fn possessions_from_graph(graph: &crate::graph::GraphReport) -> Vec<HasFact> {
    let sentences = graph
        .claims
        .iter()
        .filter(|claim| {
            claim.status == "admitted" && matches!(claim.verb.as_str(), "has" | "have" | "had")
        })
        .map(|claim| (claim.page, claim.sentence.clone()));
    possessions_from_sentences(sentences)
}

/// One stated universal negative (`No B are P`) with its provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Negative {
    pub subject: String,
    pub object: String,
    pub page: usize,
    pub sentence: String,
}

/// Negative inheritance: a class definition plus a universal negative.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegativeInheritance {
    pub class: Definition,
    pub negative: Negative,
}

/// The document's unguarded universal negatives and copula denials.
pub fn negatives_from_text(document: &str) -> Vec<Negative> {
    let flat = |text: &str| {
        text.trim()
            .trim_matches(|ch: char| ch == '.' || ch == ',' || ch == ';' || ch == ':')
            .to_ascii_lowercase()
    };
    let mut facts = Vec::new();
    for page in crate::reader::pages(document) {
        for sentence in crate::reader::sentences(&page.text) {
            if rheo_reason::spec::split_condition(&sentence).is_some() {
                continue;
            }
            let body = sentence
                .trim()
                .trim_start_matches(['>', '-', '*', ' '])
                .trim_end_matches('.');
            // Two denial shapes: a universal (`No X are Y`) and a copula
            // denial (`X is not Y`).
            let (left, right) = if let Some(rest) = body
                .strip_prefix("No ")
                .or_else(|| body.strip_prefix("no "))
            {
                let Some(pair) = rest.split_once(" are ").or_else(|| rest.split_once(" is "))
                else {
                    continue;
                };
                pair
            } else if let Some(pair) = body
                .split_once(" is not ")
                .or_else(|| body.split_once(" are not "))
            {
                pair
            } else {
                continue;
            };
            let (left, right) = (flat(left), flat(right));
            if left.is_empty() || right.is_empty() {
                continue;
            }
            facts.push(Negative {
                subject: left,
                object: right,
                page: page.number,
                sentence: sentence.trim().to_string(),
            });
        }
    }
    facts
}

/// Entail `subject has property` through a stated class: `A is B` and
/// `B has P` give `A has P`. A missing class or possession refuses.
pub fn property_inheritance(
    definitions: &[Definition],
    possessions: &[HasFact],
    subject: &str,
    property: &str,
) -> Option<Inheritance> {
    let subject_key = key(subject);
    let property_key = key(property);
    let definition = definitions
        .iter()
        .find(|definition| key(&definition.subject) == subject_key)?;
    let class_key = key(&definition.object);
    let has = possessions
        .iter()
        .find(|fact| key(&fact.subject) == class_key && key(&fact.property) == property_key)?;
    Some(Inheritance {
        class: definition.clone(),
        has: has.clone(),
    })
}

/// Entail `subject is predicate` through a stated middle. A missing middle
/// link, a different subject, or a different predicate refuses (`None`).
pub fn definitional_chain(
    definitions: &[Definition],
    subject: &str,
    predicate: &str,
) -> Option<Chain> {
    let subject = key(subject);
    let predicate = key(predicate);
    let find = |from: &str, to: &str| {
        definitions
            .iter()
            .find(|definition| key(&definition.subject) == from && key(&definition.object) == to)
    };
    for definition in definitions {
        let middle_key = key(&definition.object);
        if let (Some(first), Some(second)) =
            (find(&subject, &middle_key), find(&middle_key, &predicate))
        {
            return Some(Chain {
                // The display term keeps the premise's own spelling; only
                // the comparison above uses the normal key.
                middle: definition.object.clone(),
                first: first.clone(),
                second: second.clone(),
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn definition(subject: &str, object: &str, page: usize) -> Definition {
        Definition {
            subject: subject.to_string(),
            object: object.to_string(),
            page,
            sentence: format!("{subject} is {object}."),
        }
    }

    #[test]
    fn a_stated_middle_entails_the_conclusion() {
        let facts = vec![
            definition("a widget", "a gadget", 1),
            definition("a gadget", "a device", 2),
        ];
        let chain = definitional_chain(&facts, "a widget", "a device").expect("chain");
        assert_eq!(chain.middle, "a gadget");
        assert_eq!(chain.first.sentence, "a widget is a gadget.");
        assert_eq!(chain.first.page, 1);
        assert_eq!(chain.second.page, 2);
    }

    #[test]
    fn articles_and_plurals_share_one_key() {
        let facts = vec![
            definition("a dog", "a mammal", 1),
            definition("mammals", "animals", 2),
        ];
        let chain =
            definitional_chain(&facts, "dogs", "animal").expect("articles and plurals agree");
        assert_eq!(chain.middle, "a mammal");
        assert!(definitional_chain(&facts, "a cat", "an animal").is_none());
    }

    #[test]
    fn a_two_step_derivation_carries_every_premise() {
        let definitions = vec![
            definition("a dog", "a mammal", 1),
            definition("a mammal", "an animal", 2),
        ];
        let possessions = vec![HasFact {
            subject: "an animal".to_string(),
            property: "a heartbeat".to_string(),
            page: 3,
            sentence: "An animal has a heartbeat.".to_string(),
        }];
        let derived = derive_has(&definitions, &possessions, "a dog", "a heartbeat")
            .expect("two-step derivation");
        assert_eq!(derived.steps.len(), 3, "{derived:?}");
        assert_eq!(derived.pages, vec![1, 2, 3], "{derived:?}");
        // A missing middle link refuses; a swap refuses.
        let broken = vec![definition("a dog", "a mammal", 1)];
        assert!(derive_has(&broken, &possessions, "a dog", "a heartbeat").is_none());
        assert!(derive_has(&definitions, &possessions, "a cat", "a heartbeat").is_none());
    }

    #[test]
    fn a_three_hop_derivation_carries_every_premise() {
        let facts = vec![
            definition("a dog", "a mammal", 1),
            definition("a mammal", "an animal", 2),
            definition("an animal", "an organism", 3),
        ];
        let derived = derive_is(&facts, "a dog", "an organism").expect("three hops");
        assert_eq!(derived.steps.len(), 3, "{derived:?}");
        assert_eq!(derived.steps[2].page, 3, "{derived:?}");
        assert!(derive_is(&facts, "a cat", "an organism").is_none());
        let broken = vec![
            definition("a dog", "a mammal", 1),
            definition("an animal", "an organism", 3),
        ];
        assert!(derive_is(&broken, "a dog", "an organism").is_none());
    }

    #[test]
    fn a_negated_sentence_never_becomes_a_positive_definition() {
        assert!(Definition::new("mammals", "plants", 1, "No mammals are plants.").is_none());
        assert!(Definition::new("a dog", "a mammal", 1, "A dog is a mammal.").is_some());
        assert!(Definition::new("", "a mammal", 1, "A dog is a mammal.").is_none());
        assert!(Definition::new("a dog", "not a mammal", 1, "A dog is not a mammal.").is_none());
    }

    #[test]
    fn a_missing_premise_or_a_swap_refuses() {
        let facts = vec![definition("a widget", "a gadget", 1)];
        assert!(definitional_chain(&facts, "a widget", "a device").is_none());
        let full = vec![
            definition("a widget", "a gadget", 1),
            definition("a gadget", "a device", 2),
        ];
        assert!(definitional_chain(&full, "a gadget", "a device").is_none());
        assert!(definitional_chain(&full, "a widget", "a machine").is_none());
    }
}

/// A stated rule (`When C, S`) with its provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleFact {
    pub condition: String,
    pub consequent: String,
    pub page: usize,
    pub sentence: String,
}

/// The document's rules, from subordinate-led sentences.
pub fn rules_from_text(document: &str) -> Vec<RuleFact> {
    let mut rules = Vec::new();
    for page in crate::reader::pages(document) {
        for sentence in crate::reader::sentences(&page.text) {
            if let Some((condition, consequent)) = rheo_reason::spec::split_condition(&sentence) {
                rules.push(RuleFact {
                    condition: condition.trim().to_string(),
                    consequent: consequent.trim().to_string(),
                    page: page.number,
                    sentence: sentence.trim().to_string(),
                });
            }
        }
    }
    rules
}

/// One derived fact with its proof (page, sentence) steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedFact {
    pub subject: String,
    pub predicate: String,
    pub proof: Vec<(usize, String)>,
}

/// The closed world over one document's facts: every `Is`, `Has`, and
/// `NotIs` fact reachable by the five rules. This is the one fixed-point;
/// the answer arms are queries over it.
#[derive(Clone, Debug, Default)]
pub struct Closure {
    pub is_facts: Vec<DerivedFact>,
    pub has_facts: Vec<DerivedFact>,
    pub not_facts: Vec<DerivedFact>,
}

fn clause_key(text: &str) -> Option<(String, String, bool)> {
    let lower = text.trim().trim_end_matches('.').to_ascii_lowercase();
    let denied =
        lower.starts_with("not ") || lower.contains(" is not ") || lower.contains(" are not ");
    // A rule condition keeps its subordinator ("when a dog is an animal");
    // the clause it states is what follows it.
    let without_lead = match lower.split_once(' ') {
        Some((
            "when" | "whenever" | "if" | "unless" | "while" | "whereas" | "because" | "although"
            | "though" | "since" | "after" | "before" | "until" | "once",
            rest,
        )) => rest,
        _ => &lower,
    };
    let without_lead = without_lead.strip_prefix("then ").unwrap_or(without_lead);
    let body = without_lead.strip_prefix("not ").unwrap_or(without_lead);
    let (subject, predicate) = body
        .split_once(" is not ")
        .or_else(|| body.split_once(" are not "))
        .or_else(|| body.split_once(" is "))
        .or_else(|| body.split_once(" are "))
        .or_else(|| body.split_once(" has "))?;
    Some((key(subject), key(predicate), denied))
}

fn contains(facts: &[DerivedFact], subject: &str, predicate: &str) -> bool {
    facts
        .iter()
        .any(|fact| fact.subject == subject && fact.predicate == predicate)
}

fn record_closure_fact(field: &mut Field, kind: &str, fact: &DerivedFact, tier: Tier) {
    let path = vec![
        "prose".to_string(),
        "closure".to_string(),
        kind.to_string(),
        fact.subject.clone(),
        fact.predicate.clone(),
    ];
    let mut cell = Cell::new(path, "fact")
        .with_law("prose:chain")
        .with_tier(tier);
    cell.support.spans = fact
        .proof
        .iter()
        .map(|(page, sentence)| CellSpan::new(sentence.clone(), *page))
        .collect();
    // A derived proof cites its premise cells when their spans are a proper
    // subset of its steps, so one premise retraction cascades through the
    // whole closure movement.
    if fact.proof.len() > 1 {
        let steps: std::collections::BTreeSet<(usize, String)> =
            fact.proof.iter().cloned().collect();
        for (key, existing) in field.cells() {
            if existing.path.len() == 5
                && existing.path[0] == "prose"
                && existing.path[1] == "closure"
                && !existing.support.spans.is_empty()
                && existing.support.spans.len() < fact.proof.len()
                && existing
                    .support
                    .spans
                    .iter()
                    .all(|span| steps.contains(&(span.line, span.source.clone())))
            {
                cell.support.premises.push(key.clone());
            }
        }
    }
    field.observe(cell);
}

fn push_unique(
    field: &mut Field,
    kind: &str,
    tier: Tier,
    facts: &mut Vec<DerivedFact>,
    fact: DerivedFact,
) -> bool {
    if contains(facts, &fact.subject, &fact.predicate) {
        return false;
    }
    record_closure_fact(field, kind, &fact, tier);
    facts.push(fact);
    true
}

/// Close the document's facts under all five rules to a fixed point, recording
/// every fact and its proof steps in one field movement.
pub fn close_with_field(
    definitions: &[Definition],
    possessions: &[HasFact],
    negatives: &[Negative],
    rules: &[RuleFact],
) -> (Closure, Field) {
    let mut field = Field::new();
    let mut closure = Closure::default();
    for definition in definitions {
        if !definition.subject.is_empty() && !definition.object.is_empty() {
            push_unique(
                &mut field,
                "is",
                Tier::Observed,
                &mut closure.is_facts,
                DerivedFact {
                    subject: key(&definition.subject),
                    predicate: key(&definition.object),
                    proof: vec![(definition.page, definition.sentence.clone())],
                },
            );
        }
    }
    for fact in possessions {
        push_unique(
            &mut field,
            "has",
            Tier::Observed,
            &mut closure.has_facts,
            DerivedFact {
                subject: key(&fact.subject),
                predicate: key(&fact.property),
                proof: vec![(fact.page, fact.sentence.clone())],
            },
        );
    }
    for fact in negatives {
        push_unique(
            &mut field,
            "not_is",
            Tier::Observed,
            &mut closure.not_facts,
            DerivedFact {
                subject: key(&fact.subject),
                predicate: key(&fact.object),
                proof: vec![(fact.page, fact.sentence.clone())],
            },
        );
    }
    loop {
        let before = (
            closure.is_facts.len(),
            closure.has_facts.len(),
            closure.not_facts.len(),
        );
        // Chain: Is(A,B) + Is(B,C) => Is(A,C).
        let is_snapshot = closure.is_facts.clone();
        for first in &is_snapshot {
            for second in &is_snapshot {
                if first.predicate == second.subject {
                    let mut proof = first.proof.clone();
                    proof.extend(second.proof.clone());
                    push_unique(
                        &mut field,
                        "is",
                        Tier::Inferred,
                        &mut closure.is_facts,
                        DerivedFact {
                            subject: first.subject.clone(),
                            predicate: second.predicate.clone(),
                            proof,
                        },
                    );
                }
            }
        }
        // Inheritance: Is(A,B) + Has(B,P) => Has(A,P).
        let has_snapshot = closure.has_facts.clone();
        for fact in &is_snapshot {
            for has in &has_snapshot {
                if fact.predicate == has.subject {
                    let mut proof = fact.proof.clone();
                    proof.extend(has.proof.clone());
                    push_unique(
                        &mut field,
                        "has",
                        Tier::Inferred,
                        &mut closure.has_facts,
                        DerivedFact {
                            subject: fact.subject.clone(),
                            predicate: has.predicate.clone(),
                            proof,
                        },
                    );
                }
            }
        }
        // Negative inheritance: Is(A,B) + Not(B,P) => Not(A,P).
        let not_snapshot = closure.not_facts.clone();
        for fact in &is_snapshot {
            for negative in &not_snapshot {
                if fact.predicate == negative.subject {
                    let mut proof = fact.proof.clone();
                    proof.extend(negative.proof.clone());
                    push_unique(
                        &mut field,
                        "not_is",
                        Tier::Inferred,
                        &mut closure.not_facts,
                        DerivedFact {
                            subject: fact.subject.clone(),
                            predicate: negative.predicate.clone(),
                            proof,
                        },
                    );
                }
            }
        }
        // Ponens and tollens over rules.
        for rule in rules {
            let (Some((cond_subj, cond_pred, cond_denied)), Some((cons_subj, cons_pred, _))) =
                (clause_key(&rule.condition), clause_key(&rule.consequent))
            else {
                continue;
            };
            if !cond_denied
                && (contains(&closure.is_facts, &cond_subj, &cond_pred)
                    || contains(&closure.has_facts, &cond_subj, &cond_pred))
            {
                let premise = closure
                    .is_facts
                    .iter()
                    .chain(closure.has_facts.iter())
                    .find(|fact| fact.subject == cond_subj && fact.predicate == cond_pred)
                    .map(|fact| fact.proof.clone())
                    .unwrap_or_default();
                let mut proof = vec![(rule.page, rule.sentence.clone())];
                proof.extend(premise);
                push_unique(
                    &mut field,
                    "is",
                    Tier::Inferred,
                    &mut closure.is_facts,
                    DerivedFact {
                        subject: cons_subj.clone(),
                        predicate: cons_pred.clone(),
                        proof,
                    },
                );
            }
            if contains(&closure.not_facts, &cons_subj, &cons_pred) {
                let denial = closure
                    .not_facts
                    .iter()
                    .find(|fact| fact.subject == cons_subj && fact.predicate == cons_pred)
                    .map(|fact| fact.proof.clone())
                    .unwrap_or_default();
                let mut proof = vec![(rule.page, rule.sentence.clone())];
                proof.extend(denial);
                push_unique(
                    &mut field,
                    "not_is",
                    Tier::Inferred,
                    &mut closure.not_facts,
                    DerivedFact {
                        subject: cond_subj.clone(),
                        predicate: cond_pred.clone(),
                        proof,
                    },
                );
            }
        }
        let after = (
            closure.is_facts.len(),
            closure.has_facts.len(),
            closure.not_facts.len(),
        );
        if after == before {
            break;
        }
    }
    let view = Closure::from_field(&field).unwrap_or(closure);
    (view, field)
}

/// Close the document's facts under all five rules to a fixed point.
pub fn close(
    definitions: &[Definition],
    possessions: &[HasFact],
    negatives: &[Negative],
    rules: &[RuleFact],
) -> Closure {
    close_with_field(definitions, possessions, negatives, rules).0
}

impl FieldProjection for Closure {
    fn project_into(&self, field: &mut Field) {
        for fact in &self.is_facts {
            record_closure_fact(field, "is", fact, Tier::Inferred);
        }
        for fact in &self.has_facts {
            record_closure_fact(field, "has", fact, Tier::Inferred);
        }
        for fact in &self.not_facts {
            record_closure_fact(field, "not_is", fact, Tier::Inferred);
        }
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let mut closure = Closure::default();
        for (_, cell) in field.cells() {
            if cell.path.len() != 5 || cell.path[0] != "prose" || cell.path[1] != "closure" {
                continue;
            }
            let proof: Vec<(usize, String)> = cell
                .support
                .spans
                .iter()
                .map(|span| (span.line, span.source.clone()))
                .collect();
            if proof.is_empty() {
                return Err(format!(
                    "closure projection: fact `{}`/`{}` has no proof step",
                    cell.path[3], cell.path[4]
                ));
            }
            let fact = DerivedFact {
                subject: cell.path[3].clone(),
                predicate: cell.path[4].clone(),
                proof,
            };
            let target = match cell.path[2].as_str() {
                "is" => &mut closure.is_facts,
                "has" => &mut closure.has_facts,
                "not_is" => &mut closure.not_facts,
                other => {
                    return Err(format!("closure projection: unknown fact kind `{other}`"));
                }
            };
            if !contains(target, &fact.subject, &fact.predicate) {
                target.push(fact);
            }
        }
        Ok(closure)
    }
}

impl Closure {
    pub fn is(&self, subject: &str, predicate: &str) -> Option<&DerivedFact> {
        self.is_facts
            .iter()
            .find(|fact| fact.subject == key(subject) && fact.predicate == key(predicate))
    }
    pub fn has(&self, subject: &str, property: &str) -> Option<&DerivedFact> {
        self.has_facts
            .iter()
            .find(|fact| fact.subject == key(subject) && fact.predicate == key(property))
    }
    pub fn not_is(&self, subject: &str, predicate: &str) -> Option<&DerivedFact> {
        self.not_facts
            .iter()
            .find(|fact| fact.subject == key(subject) && fact.predicate == key(predicate))
    }
}

#[cfg(test)]
mod closure_tests {
    use super::*;

    fn def(subject: &str, object: &str, page: usize) -> Definition {
        Definition {
            subject: subject.to_string(),
            object: object.to_string(),
            page,
            sentence: format!("{subject} is {object}."),
        }
    }

    fn has(subject: &str, property: &str, page: usize) -> HasFact {
        HasFact {
            subject: subject.to_string(),
            property: property.to_string(),
            page,
            sentence: format!("{subject} has {property}."),
        }
    }

    #[test]
    fn a_derived_premise_feeds_ponens() {
        let definitions = vec![def("a dog", "a mammal", 1), def("a mammal", "an animal", 2)];
        let rules = vec![RuleFact {
            condition: "a dog is an animal".to_string(),
            consequent: "the laboratory is closed".to_string(),
            page: 3,
            sentence: "When a dog is an animal, the laboratory is closed.".to_string(),
        }];
        let closure = close(&definitions, &[], &[], &rules);
        let fact = closure
            .is("the laboratory", "closed")
            .expect("ponens over a derived premise");
        assert_eq!(fact.proof.len(), 3, "{fact:?}");
    }

    #[test]
    fn a_derived_denial_feeds_tollens() {
        let definitions = vec![def("a dog", "a mammal", 1)];
        let negatives = vec![Negative {
            subject: "mammals".to_string(),
            object: "classified".to_string(),
            page: 2,
            sentence: "No mammals are classified.".to_string(),
        }];
        let rules = vec![RuleFact {
            condition: "a dog is classified".to_string(),
            consequent: "the laboratory is closed".to_string(),
            page: 3,
            sentence: "When a dog is classified, the laboratory is closed.".to_string(),
        }];
        let closure = close(&definitions, &[], &negatives, &rules);
        let fact = closure
            .not_is("a dog", "classified")
            .expect("tollens over a derived denial");
        assert!(!fact.proof.is_empty(), "{fact:?}");
    }

    #[test]
    fn closure_round_trips_through_field_and_premise_retraction_cascades() {
        let definitions = vec![def("a dog", "a mammal", 1), def("a mammal", "an animal", 2)];
        let (closure, field) = close_with_field(&definitions, &[], &[], &[]);
        let fact = closure.is("a dog", "an animal").expect("derived fact");
        assert_eq!(fact.proof.len(), 2, "{fact:?}");
        let mut projected = Field::new();
        closure.project_into(&mut projected);
        let replayed =
            Closure::from_field(&Field::replay(projected.events())).expect("closure replay");
        assert_eq!(
            replayed.is("a dog", "an animal").map(|fact| &fact.proof),
            Some(&fact.proof)
        );
        let base_key = field
            .cells()
            .find(|(_, cell)| {
                cell.path.len() == 5
                    && cell.path[0] == "prose"
                    && cell.path[1] == "closure"
                    && cell.path[2] == "is"
                    && cell.path[3] == "dog"
                    && cell.path[4] == "mammal"
            })
            .map(|(key, _)| key.clone())
            .expect("base fact cell");
        let mut retracted = field.clone();
        let removed = retracted.retract_cascade(&base_key, "definition withdrawn");
        assert!(removed.contains(&base_key));
        let after = Closure::from_field(&retracted).expect("retracted closure");
        assert!(after.is("a mammal", "an animal").is_some());
        assert!(after.is("a dog", "an animal").is_none());
    }

    #[test]
    fn a_broken_chain_derives_nothing() {
        let definitions = vec![def("a dog", "a mammal", 1)];
        let possessions = vec![has("an animal", "a heartbeat", 2)];
        let closure = close(&definitions, &possessions, &[], &[]);
        assert!(closure.has("a dog", "a heartbeat").is_none());
        assert!(closure.has("a mammal", "a heartbeat").is_none());
    }
}

/// One fact derivation for a document, whichever front-end supplies the
/// sentences: the graph's admitted claims when a graph exists, else the
/// document text. Definitions and possessions come from the graph when
/// present; negatives and rules are text derivations (the ledger carries
/// no rule facts), so a bundle is always complete.
#[derive(Clone, Debug, Default)]
pub struct FactBundle {
    pub definitions: Vec<Definition>,
    pub possessions: Vec<HasFact>,
    pub negatives: Vec<Negative>,
    pub rules: Vec<RuleFact>,
}

impl FactBundle {
    /// From document text alone (the answer path without a graph).
    pub fn from_text(document: &str) -> Self {
        Self {
            definitions: facts_from_text(document),
            possessions: has_facts_from_text(document),
            negatives: negatives_from_text(document),
            rules: rules_from_text(document),
        }
    }

    /// From the compact ledger when one exists, with text rules and
    /// negatives (the graph states no rule facts of its own).
    pub fn from_graph(graph: &crate::graph::GraphReport, document: Option<&str>) -> Self {
        let mut bundle = Self {
            definitions: facts_from_graph(graph),
            possessions: possessions_from_graph(graph),
            negatives: Vec::new(),
            rules: Vec::new(),
        };
        if let Some(document) = document {
            bundle.negatives = negatives_from_text(document);
            bundle.rules = rules_from_text(document);
        }
        bundle
    }

    /// The fixed-point closure over this bundle's facts.
    pub fn close(&self) -> Closure {
        close(
            &self.definitions,
            &self.possessions,
            &self.negatives,
            &self.rules,
        )
    }

    /// The same closure plus its field movement (facts, proof spans, tiers).
    pub fn close_with_field(&self) -> (Closure, Field) {
        close_with_field(
            &self.definitions,
            &self.possessions,
            &self.negatives,
            &self.rules,
        )
    }
}
