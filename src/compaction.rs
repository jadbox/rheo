//! Safe canonical compaction.
//!
//! This module only does things that are true by construction:
//!
//! - alpha-renaming (variables are rule-local);
//! - body-order normalization (positive conjunction is commutative);
//! - exact duplicate body-literal removal (conjunction is idempotent);
//! - exact canonical-rule deduplication.
//!
//! General rule subsumption and entity merge are deliberately **not** here.
//! They need their own soundness proof and closure-hash gate.

use crate::syntax::{Atom, Rule, Span, Term};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalRule {
    pub head: Atom,
    pub body: Vec<Atom>,
    /// All source spans that contributed to this canonical rule.
    pub spans: Vec<Span>,
    /// Original body-literal count summed over the merged rules.
    pub raw_body_literals: usize,
}

/// The uncompacted view, used by the closure-equality gate.
pub fn raw_rules(rules: &[Rule]) -> Vec<CanonicalRule> {
    rules
        .iter()
        .map(|rule| CanonicalRule {
            head: rule.head.clone(),
            body: rule.body.clone(),
            spans: vec![rule.span.clone()],
            raw_body_literals: rule.body.len(),
        })
        .collect()
}

/// Alpha-canonicalize, normalize body order, remove duplicate body literals,
/// and merge exact duplicate rules. The first span is the display span; all
/// spans are retained in `CanonicalRule::spans`.
pub fn canonicalize_rules(rules: &[Rule]) -> Vec<CanonicalRule> {
    let mut by_key: BTreeMap<String, CanonicalRule> = BTreeMap::new();
    for rule in rules {
        let (head, body) = canonicalize_rule(rule);
        let key = rule_key(&head, &body);
        by_key
            .entry(key)
            .and_modify(|existing| {
                existing.spans.push(rule.span.clone());
                existing.raw_body_literals += rule.body.len();
            })
            .or_insert_with(|| CanonicalRule {
                head,
                body,
                spans: vec![rule.span.clone()],
                raw_body_literals: rule.body.len(),
            });
    }
    by_key.into_values().collect()
}

fn canonicalize_rule(rule: &Rule) -> (Atom, Vec<Atom>) {
    let mut vars = BTreeMap::new();
    let head = normalize_atom(&rule.head, &mut vars);
    let mut body: Vec<Atom> = rule
        .body
        .iter()
        .map(|atom| normalize_atom(atom, &mut vars))
        .collect();
    body.sort_by_key(atom_key);
    body.dedup();
    (head, body)
}

fn normalize_atom(atom: &Atom, vars: &mut BTreeMap<String, String>) -> Atom {
    let args = atom
        .args
        .iter()
        .map(|term| match term {
            Term::Const(name) => Term::Const(name.clone()),
            Term::Var(name) => {
                if let Some(normalized) = vars.get(name) {
                    Term::Var(normalized.clone())
                } else {
                    let normalized = format!("v{}", vars.len());
                    vars.insert(name.clone(), normalized.clone());
                    Term::Var(normalized)
                }
            }
        })
        .collect();
    Atom {
        pred: atom.pred.clone(),
        args,
        negated: atom.negated,
    }
}

fn rule_key(head: &Atom, body: &[Atom]) -> String {
    let body = body.iter().map(atom_key).collect::<Vec<_>>().join(",");
    format!("{}:-{}", atom_key(head), body)
}

pub fn atom_key(atom: &Atom) -> String {
    let args = atom
        .args
        .iter()
        .map(|term| match term {
            Term::Const(name) => name.clone(),
            Term::Var(name) => format!("?{name}"),
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{}{}({})",
        if atom.negated { "!" } else { "" },
        atom.pred,
        args
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse_program;

    fn rules(input: &str) -> Vec<Rule> {
        parse_program(input).unwrap().rules
    }

    #[test]
    fn alpha_and_body_order_collapse() {
        let rules = rules(
            r#"
            pred edge(agent, agent).
            pred two(agent, agent).
            rule @src("a") two(?x, ?z) :- edge(?x, ?y), edge(?y, ?z).
            rule @src("b") two(?a, ?c) :- edge(?b, ?c), edge(?a, ?b).
            "#,
        );
        let canonical = canonicalize_rules(&rules);
        assert_eq!(canonical.len(), 1);
        assert_eq!(canonical[0].body.len(), 2);
        assert_eq!(canonical[0].spans.len(), 2);
        assert_eq!(canonical[0].raw_body_literals, 4);
    }

    #[test]
    fn duplicate_body_literals_are_removed() {
        let rules = rules(
            r#"
            pred p(agent).
            pred h(agent).
            rule @src("a") h(?x) :- p(?x), p(?x).
            "#,
        );
        let canonical = canonicalize_rules(&rules);
        assert_eq!(canonical.len(), 1);
        assert_eq!(canonical[0].body.len(), 1);
        assert_eq!(canonical[0].raw_body_literals, 2);
    }

    #[test]
    fn distinct_rules_are_kept() {
        let rules = rules(
            r#"
            pred p(agent).
            pred q(agent).
            pred h(agent).
            rule @src("a") h(?x) :- p(?x).
            rule @src("b") h(?x) :- q(?x).
            "#,
        );
        let canonical = canonicalize_rules(&rules);
        assert_eq!(canonical.len(), 2);
    }

    #[test]
    fn body_order_is_canonical() {
        let rules = rules(
            r#"
            pred p(agent, agent).
            pred q(agent, agent).
            pred h(agent).
            rule @src("a") h(?x) :- q(?x, ?y), p(?x, ?y).
            rule @src("b") h(?x) :- p(?x, ?y), q(?x, ?y).
            "#,
        );
        let canonical = canonicalize_rules(&rules);
        assert_eq!(canonical.len(), 1);
        assert_eq!(canonical[0].body.len(), 2);
    }
}
