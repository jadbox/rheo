//! The definitional chain, one law for two front-ends (P8.00, 2026-12-08).
//!
//! Two stated definitions `A is B` and `B is C` entail `A is C`. The compact
//! projection states this as the Datalog rule `definitional-chain` over the
//! is-a facts the graph derives; the answer path has no WordNet and cannot
//! build that graph, so it supplies the same two-premise facts from the
//! document text. Both call this function: one law, two fact sources — the
//! residual boundary is the fact derivation, never the reasoning.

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
pub fn facts_from_text(document: &str) -> Vec<Definition> {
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
            // A universal negative is a different fact (`No X are Y`),
            // never a positive definition of `no X`.
            let lowered = body.to_ascii_lowercase();
            if lowered.starts_with("no ")
                || lowered.starts_with("not ")
                || lowered.starts_with("never ")
            {
                continue;
            }
            let Some((left, right)) = body
                .split_once(" is ")
                .or_else(|| body.split_once(" are "))
            else {
                continue;
            };
            let (left, right) = (flat(left), flat(right));
            if left.is_empty() || right.is_empty() || right.contains(" not ") || left.len() > 60 {
                continue;
            }
            facts.push(Definition {
                subject: left,
                object: right,
                page: page.number,
                sentence: sentence.trim().to_string(),
            });
        }
    }
    facts
}

/// The graph's admitted copula claims as chain facts: the compact
/// projection's front-end. Every `state`/`definition`/`property` claim whose
/// subject and object are words becomes one fact, so the same `Chain` law
/// below answers from the ledger exactly as it does from text.
pub fn facts_from_graph(graph: &crate::graph::GraphReport) -> Vec<Definition> {
    let flat = |text: &str| {
        text.trim()
            .trim_matches(|ch: char| ch == '.' || ch == ',' || ch == ';' || ch == ':')
            .to_ascii_lowercase()
    };
    let mut facts = Vec::new();
    for claim in &graph.claims {
        if claim.status != "admitted" {
            continue;
        }
        let (subject, object) = (flat(&claim.subject), flat(&claim.object));
        if subject.is_empty() || object.is_empty() || object.contains(" not ") {
            continue;
        }
        if claim.verb != "is" && claim.verb != "are" {
            continue;
        }
        facts.push(Definition {
            subject,
            object,
            page: claim.page,
            sentence: claim.sentence.clone(),
        });
    }
    facts
}

/// The comparison key for a class term: lowercase, articles/quantifiers
/// dropped, and a plural `-s` singularised. The graph front-end already
/// strips articles and lemmatises while text does not, so the law compares
/// keys — the cited sentence keeps its own spelling.
pub fn key(term: &str) -> String {
    let mut text = term.trim().to_ascii_lowercase();
    loop {
        let stripped = ["a ", "an ", "the ", "every ", "each ", "all ", "some ", "no ", "any ", "this ", "that "]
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

/// A derived `Is` with its proof: every definition used, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedIs {
    pub steps: Vec<Definition>,
}

/// The transitive closure over `Is` facts: `A is B`, `B is C`, `C is D`
/// derives `A is D` with all three premises. One fixed-point; the two-hop
/// `definitional_chain` is its depth-2 special case.
pub fn derive_is(
    definitions: &[Definition],
    subject: &str,
    predicate: &str,
) -> Option<DerivedIs> {
    let subject_key = key(subject);
    let predicate_key = key(predicate);
    let mut closure: Vec<(String, Vec<Definition>)> = definitions
        .iter()
        .filter(|definition| key(&definition.subject) == subject_key)
        .map(|definition| (key(&definition.object), vec![definition.clone()]))
        .collect();
    loop {
        if let Some((_, proof)) = closure.iter().find(|(object, _)| object == &predicate_key) {
            return Some(DerivedIs { steps: proof.clone() });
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
pub fn has_facts_from_text(document: &str) -> Vec<HasFact> {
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
            let Some((left, right)) = body
                .split_once(" has ")
                .or_else(|| body.split_once(" have "))
                .or_else(|| body.split_once(" had "))
            else {
                continue;
            };
            let (left, right) = (flat(left), flat(right));
            if left.is_empty() || right.is_empty() || right.contains(" not ") {
                continue;
            }
            facts.push(HasFact {
                subject: left,
                property: right,
                page: page.number,
                sentence: sentence.trim().to_string(),
            });
        }
    }
    facts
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

/// The document's unguarded `No X are Y` / `No X is Y` statements.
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
            let Some(rest) = body.strip_prefix("No ").or_else(|| body.strip_prefix("no ")) else {
                continue;
            };
            let Some((left, right)) = rest
                .split_once(" are ")
                .or_else(|| rest.split_once(" is "))
            else {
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

/// Entail `No subject are predicate`: `A is B` and `No B are P` give
/// `No A are P`. A missing negative or class refuses.
pub fn negative_inheritance(
    definitions: &[Definition],
    negatives: &[Negative],
    subject: &str,
    predicate: &str,
) -> Option<NegativeInheritance> {
    let subject_key = key(subject);
    let predicate_key = key(predicate);
    let definition = definitions
        .iter()
        .find(|definition| key(&definition.subject) == subject_key)?;
    let class_key = key(&definition.object);
    let negative = negatives.iter().find(|fact| {
        key(&fact.subject) == class_key && key(&fact.object) == predicate_key
    })?;
    Some(NegativeInheritance {
        class: definition.clone(),
        negative: negative.clone(),
    })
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
        let facts = vec![definition("a widget", "a gadget", 1), definition("a gadget", "a device", 2)];
        let chain = definitional_chain(&facts, "a widget", "a device").expect("chain");
        assert_eq!(chain.middle, "a gadget");
        assert_eq!(chain.first.sentence, "a widget is a gadget.");
        assert_eq!(chain.first.page, 1);
        assert_eq!(chain.second.page, 2);
    }

    #[test]
    fn articles_and_plurals_share_one_key() {
        let facts = vec![definition("a dog", "a mammal", 1), definition("mammals", "animals", 2)];
        let chain = definitional_chain(&facts, "dogs", "animal").expect("articles and plurals agree");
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
        let broken = vec![definition("a dog", "a mammal", 1), definition("an animal", "an organism", 3)];
        assert!(derive_is(&broken, "a dog", "an organism").is_none());
    }

    #[test]
    fn a_missing_premise_or_a_swap_refuses() {
        let facts = vec![definition("a widget", "a gadget", 1)];
        assert!(definitional_chain(&facts, "a widget", "a device").is_none());
        let full = vec![definition("a widget", "a gadget", 1), definition("a gadget", "a device", 2)];
        assert!(definitional_chain(&full, "a gadget", "a device").is_none());
        assert!(definitional_chain(&full, "a widget", "a machine").is_none());
    }
}
