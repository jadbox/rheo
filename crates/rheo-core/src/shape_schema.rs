//! Declarative shape-scheme registry: one table owns the canonical typed
//! slots and short surface cues for learned shape schemes. Prose, code, and
//! domain-to-shape absorption read the same rows.

use std::collections::BTreeMap;

pub struct ShapeSpec {
    pub scheme: &'static str,
    pub slots: &'static [(&'static str, &'static str)],
    pub surface_cues: &'static [(&'static str, &'static str)],
}

pub static SHAPE_SPECS: [ShapeSpec; 24] = [
    ShapeSpec { scheme: "definition", slots: &[("term", "term"), ("definiens", "clause")], surface_cues: &[("term", " is "), ("definiens", " defined as "), ("definiens", " refers to "), ("definiens", " means ")] },
    ShapeSpec { scheme: "conditional", slots: &[("premise", "clause"), ("conclusion", "clause")], surface_cues: &[("premise", "if "), ("conclusion", "then "), ("premise", "when "), ("conclusion", "implies ")] },
    ShapeSpec { scheme: "rule", slots: &[("head", "predicate"), ("body", "clause")], surface_cues: &[("body", ":-"), ("head", "Rule:"), ("head", "rule:")] },
    ShapeSpec { scheme: "law", slots: &[("lhs", "expression"), ("rhs", "expression")], surface_cues: &[("lhs", "Law:"), ("lhs", "law:"), ("rhs", "=")] },
    ShapeSpec { scheme: "equation", slots: &[("lhs", "expression"), ("rhs", "expression")], surface_cues: &[("rhs", "=")] },
    ShapeSpec { scheme: "argument", slots: &[("premise", "clause"), ("conclusion", "clause")], surface_cues: &[("premise", "because"), ("conclusion", "therefore"), ("conclusion", "thus")] },
    ShapeSpec { scheme: "contrast", slots: &[("left", "clause"), ("right", "clause")], surface_cues: &[("right", "however"), ("right", "but"), ("right", "although")] },
    ShapeSpec { scheme: "example", slots: &[("concept", "entity"), ("instance", "clause")], surface_cues: &[("instance", "for example"), ("instance", "e.g.")] },
    ShapeSpec { scheme: "query", slots: &[("subject", "entity"), ("predicate", "relation")], surface_cues: &[("predicate", "?")] },
    ShapeSpec { scheme: "claim", slots: &[("subject", "term"), ("predicate", "relation")], surface_cues: &[("predicate", " is "), ("predicate", " are ")] },
    ShapeSpec { scheme: "proof", slots: &[("claim", "clause"), ("support", "clause")], surface_cues: &[("claim", "Proof"), ("claim", "proof"), ("support", "because")] },
    ShapeSpec { scheme: "theorem", slots: &[("claim", "clause")], surface_cues: &[("claim", "Theorem"), ("claim", "theorem")] },
    ShapeSpec { scheme: "lemma", slots: &[("claim", "clause")], surface_cues: &[("claim", "Lemma"), ("claim", "lemma")] },
    ShapeSpec { scheme: "proposition", slots: &[("claim", "clause")], surface_cues: &[("claim", "Proposition"), ("claim", "PROP.")] },
    ShapeSpec { scheme: "corollary", slots: &[("claim", "clause")], surface_cues: &[("claim", "Corollary"), ("claim", "corollary")] },
    ShapeSpec { scheme: "axiom", slots: &[("claim", "clause")], surface_cues: &[("claim", "Axiom"), ("claim", "AXIOM")] },
    ShapeSpec { scheme: "reference", slots: &[("entry", "term")], surface_cues: &[("entry", "<"), ("entry", "attribute")] },
    ShapeSpec { scheme: "component", slots: &[("role", "term")], surface_cues: &[("role", "component"), ("role", "module")] },
    ShapeSpec { scheme: "command", slots: &[("operation", "operation")], surface_cues: &[("operation", "$ "), ("operation", "command")] },
    ShapeSpec { scheme: "construction", slots: &[("state", "term"), ("input", "term"), ("rules", "clause"), ("render", "term"), ("running", "term")], surface_cues: &[] },
    ShapeSpec { scheme: "form", slots: &[("board", "term"), ("motion", "term"), ("collectibles", "term"), ("adversary", "term"), ("input", "term"), ("score", "term"), ("render", "term"), ("loop", "term")], surface_cues: &[] },
    ShapeSpec { scheme: "change_plan", slots: &[("rows", "change_rows")], surface_cues: &[] },
    ShapeSpec { scheme: "operation", slots: &[("subject", "term"), ("object", "term")], surface_cues: &[("operation", "fn "), ("operation", "func "), ("operation", "def "), ("operation", "function ")] },
    ShapeSpec { scheme: "document_form", slots: &[], surface_cues: &[("definition", "Definition"), ("procedure", "1."), ("constraint", "Warning:"), ("example", "Example:"), ("code", "```")] },
];

pub fn spec(scheme: &str) -> Option<&'static ShapeSpec> {
    SHAPE_SPECS.iter().find(|spec| spec.scheme == scheme)
}

pub fn slots(scheme: &str) -> Option<BTreeMap<String, String>> {
    spec(scheme).map(|spec| {
        spec.slots
            .iter()
            .map(|(role, kind)| ((*role).to_string(), (*kind).to_string()))
            .collect()
    })
}

pub fn surface_cues(scheme: &str) -> &'static [(&'static str, &'static str)] {
    spec(scheme).map(|spec| spec.surface_cues).unwrap_or(&[])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_table_is_the_single_scheme_and_slot_source() {
        assert_eq!(slots("conditional").unwrap().get("premise").map(String::as_str), Some("clause"));
        assert_eq!(slots("rule").unwrap().get("head").map(String::as_str), Some("predicate"));
        assert!(spec("proof").is_some());
        assert!(slots("form").unwrap().contains_key("adversary"));
        assert!(surface_cues("conditional").iter().any(|(_, cue)| *cue == "then "));
    }
}
