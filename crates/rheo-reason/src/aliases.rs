//! Term-level aliases and deterministic canonical representatives.
//!
//! Aliases merge **terms**, never propositions. A connected component of alias
//! edges is represented by its lexicographic minimum, which makes the result
//! idempotent, commutative, associative, and independent of declaration order.

use crate::canonical::GroundAtom;
use crate::syntax::{Alias, Atom, Rule, Term};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TermAliases {
    canonical: BTreeMap<String, String>,
    edges: Vec<Alias>,
}

impl TermAliases {
    pub fn from_aliases(aliases: &[Alias]) -> Self {
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for alias in aliases {
            adjacency
                .entry(alias.left.clone())
                .or_default()
                .insert(alias.right.clone());
            adjacency
                .entry(alias.right.clone())
                .or_default()
                .insert(alias.left.clone());
        }

        let mut canonical = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for start in adjacency.keys() {
            if !seen.insert(start.clone()) {
                continue;
            }
            let mut component = Vec::new();
            let mut queue = VecDeque::from([start.clone()]);
            while let Some(term) = queue.pop_front() {
                component.push(term.clone());
                if let Some(neighbors) = adjacency.get(&term) {
                    for next in neighbors {
                        if seen.insert(next.clone()) {
                            queue.push_back(next.clone());
                        }
                    }
                }
            }
            let representative = component
                .iter()
                .min()
                .expect("a component has at least one term")
                .to_string();
            for term in component {
                canonical.insert(term, representative.clone());
            }
        }

        Self {
            canonical,
            edges: aliases.to_vec(),
        }
    }

    pub fn canonical<'a>(&'a self, term: &'a str) -> &'a str {
        self.canonical.get(term).map(String::as_str).unwrap_or(term)
    }

    /// Substitute constants, leave variables untouched.
    pub fn canonical_atom(&self, atom: &Atom) -> Atom {
        Atom {
            pred: atom.pred.clone(),
            args: atom
                .args
                .iter()
                .map(|term| match term {
                    Term::Const(name) => Term::Const(self.canonical(name).to_string()),
                    Term::Var(name) => Term::Var(name.clone()),
                })
                .collect(),
            negated: atom.negated,
        }
    }

    pub fn canonical_rule(&self, rule: &Rule) -> Rule {
        Rule {
            head: self.canonical_atom(&rule.head),
            body: rule
                .body
                .iter()
                .map(|atom| self.canonical_atom(atom))
                .collect(),
            span: rule.span.clone(),
            line: rule.line,
        }
    }

    pub fn canonical_ground_atom(&self, atom: &GroundAtom) -> GroundAtom {
        GroundAtom {
            pred: atom.pred.clone(),
            args: atom
                .args
                .iter()
                .map(|arg| self.canonical(arg).to_string())
                .collect(),
            negated: atom.negated,
        }
    }

    pub fn merged_terms(&self) -> usize {
        self.canonical
            .iter()
            .filter(|(term, representative)| term.as_str() != representative.as_str())
            .count()
    }

    pub fn edges(&self) -> &[Alias] {
        &self.edges
    }

    pub fn len(&self) -> usize {
        self.edges.len()
    }

    pub fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::{Span, parse_atom};

    fn alias(left: &str, right: &str) -> Alias {
        Alias {
            left: left.to_string(),
            right: right.to_string(),
            span: Span::new("test"),
            line: 0,
        }
    }

    #[test]
    fn merge_is_order_independent() {
        let ab = TermAliases::from_aliases(&[alias("a", "b"), alias("b", "c")]);
        let ba = TermAliases::from_aliases(&[alias("b", "c"), alias("a", "b")]);
        assert_eq!(ab.canonical("a"), "a");
        assert_eq!(ab.canonical("b"), "a");
        assert_eq!(ab.canonical("c"), "a");
        assert_eq!(ab.canonical("c"), ba.canonical("c"));
        assert_eq!(ab.canonical("z"), "z");
    }

    #[test]
    fn merge_is_idempotent() {
        let once = TermAliases::from_aliases(&[alias("bob", "robert")]);
        let twice = TermAliases::from_aliases(&[alias("bob", "robert"), alias("bob", "robert")]);
        // The representative is the lexicographic minimum.
        assert_eq!(once.canonical("bob"), "bob");
        assert_eq!(once.canonical("robert"), "bob");
        assert_eq!(once.canonical("robert"), twice.canonical("robert"));
        assert_eq!(once.merged_terms(), twice.merged_terms());
        assert_eq!(once.merged_terms(), 1);
    }

    #[test]
    fn variables_are_not_substituted() {
        let aliases = TermAliases::from_aliases(&[alias("bob", "robert")]);
        let atom = parse_atom("p(?x, robert)").unwrap();
        let canonical = aliases.canonical_atom(&atom);
        assert_eq!(crate::compaction::atom_key(&canonical), "p(?x,bob)");
    }

    #[test]
    fn ground_atoms_and_rules_are_substituted() {
        let aliases = TermAliases::from_aliases(&[alias("bob", "robert")]);
        let atom = GroundAtom::new("p", vec!["robert".to_string()]);
        assert_eq!(aliases.canonical_ground_atom(&atom).key(), "p(bob)");

        let program = crate::syntax::parse_program(
            "pred p(agent).\npred q(agent).\nrule @src(\"r\") q(robert) :- p(robert).",
        )
        .unwrap();
        let rule = aliases.canonical_rule(&program.rules[0]);
        assert_eq!(crate::compaction::atom_key(&rule.head), "q(bob)");
        assert_eq!(crate::compaction::atom_key(&rule.body[0]), "p(bob)");
    }

    #[test]
    fn self_alias_is_a_no_op() {
        let aliases = TermAliases::from_aliases(&[alias("bob", "bob")]);
        assert_eq!(aliases.canonical("bob"), "bob");
        assert_eq!(aliases.merged_terms(), 0);
    }

    #[test]
    fn an_empty_alias_set_has_no_edges() {
        let aliases = TermAliases::default();
        assert_eq!(aliases.len(), 0);
        assert!(aliases.is_empty());
    }
}
