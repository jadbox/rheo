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

/// Entail `subject is predicate` through a stated middle. A missing middle
/// link, a different subject, or a different predicate refuses (`None`).
pub fn definitional_chain(
    definitions: &[Definition],
    subject: &str,
    predicate: &str,
) -> Option<Chain> {
    let find = |from: &str, to: &str| {
        definitions
            .iter()
            .find(|definition| definition.subject == from && definition.object == to)
    };
    for definition in definitions {
        let middle = &definition.object;
        if let (Some(first), Some(second)) = (find(subject, middle), find(middle, predicate)) {
            return Some(Chain {
                middle: middle.clone(),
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
        assert_eq!(chain.first.page, 1);
        assert_eq!(chain.second.page, 2);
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
