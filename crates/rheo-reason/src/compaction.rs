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

use crate::canonical::constant_key;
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
/// and merge exact duplicate rules. Spans are sorted by source label, so the
/// display span does not depend on source order; all spans are retained.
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
    let mut rules: Vec<CanonicalRule> = by_key.into_values().collect();
    for rule in &mut rules {
        rule.spans.sort_by(|left, right| {
            (left.source.as_ref(), left.order).cmp(&(right.source.as_ref(), right.order))
        });
    }
    rules
}

/// Drop rules that are subsumed by an earlier, more general rule.
///
/// `rules` must be in canonical-key order (as returned by
/// [`canonicalize_rules`]). A rule `S` is dropped only when an earlier rule `R`
/// has a proven substitution `θ` with `head(R)θ = head(S)` and
/// `body(R)θ ⊆ body(S)`. The subsumer's interval contains the subsumed rule's
/// interval, so pointwise truth is preserved even when the exact interval set
/// loses the narrower derivation. All subsumed spans move to the subsumer.
pub fn subsume_rules(rules: &mut Vec<CanonicalRule>) -> usize {
    let mut keep = vec![true; rules.len()];
    for specific in 0..rules.len() {
        if !keep[specific] {
            continue;
        }
        for general in 0..rules.len() {
            if general == specific || !keep[general] {
                continue;
            }
            if !subsumes(&rules[general], &rules[specific]) {
                continue;
            }
            // Mutual subsumption is equivalence; keep the smaller canonical key.
            let drop_specific = if subsumes(&rules[specific], &rules[general]) {
                rule_key(&rules[general].head, &rules[general].body)
                    < rule_key(&rules[specific].head, &rules[specific].body)
            } else {
                true
            };
            if drop_specific {
                keep[specific] = false;
                let spans = rules[specific].spans.clone();
                let raw_body_literals = rules[specific].raw_body_literals;
                rules[general].spans.extend(spans);
                rules[general].raw_body_literals += raw_body_literals;
                break;
            }
        }
    }
    let before = rules.len();
    let mut index = 0;
    rules.retain(|_| {
        let keep_this = keep[index];
        index += 1;
        keep_this
    });
    before - rules.len()
}

fn subsumes(general: &CanonicalRule, specific: &CanonicalRule) -> bool {
    let mut theta = BTreeMap::new();
    if !match_atom(&general.head, &specific.head, &mut theta) {
        return false;
    }
    let mut used = vec![false; specific.body.len()];
    match_body(&general.body, &specific.body, &mut used, &mut theta)
}

/// One-way matching: bind variables in `pattern` to terms in `target`; never
/// substitute the target's variables. A constant pattern matches only the same
/// constant, so a more specific rule never subsumes a more general one.
fn match_atom(pattern: &Atom, target: &Atom, theta: &mut BTreeMap<String, Term>) -> bool {
    if pattern.pred != target.pred
        || pattern.args.len() != target.args.len()
        || pattern.negated != target.negated
    {
        return false;
    }
    for (pattern_term, target_term) in pattern.args.iter().zip(&target.args) {
        match pattern_term {
            Term::Const(name) => {
                if !matches!(target_term, Term::Const(other) if other == name) {
                    return false;
                }
            }
            Term::Var(name) => match theta.get(name) {
                Some(bound) if bound != target_term => return false,
                Some(_) => {}
                None => {
                    theta.insert(name.clone(), target_term.clone());
                }
            },
        }
    }
    true
}

fn match_body(
    general: &[Atom],
    specific: &[Atom],
    used: &mut [bool],
    theta: &mut BTreeMap<String, Term>,
) -> bool {
    let Some(pattern) = general.first() else {
        return true;
    };
    for (index, target) in specific.iter().enumerate() {
        if used[index] {
            continue;
        }
        let mut trial = theta.clone();
        if match_atom(pattern, target, &mut trial) {
            used[index] = true;
            if match_body(&general[1..], specific, used, &mut trial) {
                *theta = trial;
                return true;
            }
            used[index] = false;
        }
    }
    false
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
            Term::Const(name) => constant_key(name),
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
    fn general_rule_subsumes_specific() {
        let rules = rules(
            r#"
            pred p(agent).
            pred q(agent).
            pred h(agent).
            rule @src("general") h(?x) :- p(?x).
            rule @src("specific") h(?x) :- p(?x), q(?x).
            "#,
        );
        let mut canonical = canonicalize_rules(&rules);
        assert_eq!(canonical.len(), 2);
        assert_eq!(subsume_rules(&mut canonical), 1);
        assert_eq!(canonical.len(), 1);
        assert_eq!(canonical[0].body.len(), 1);
        assert_eq!(canonical[0].spans.len(), 2);
    }

    #[test]
    fn non_subsuming_rules_are_kept() {
        let rules = rules(
            r#"
            pred p(agent).
            pred q(agent).
            pred h(agent).
            rule @src("a") h(?x) :- p(?x).
            rule @src("b") h(?x) :- q(?x).
            "#,
        );
        let mut canonical = canonicalize_rules(&rules);
        assert_eq!(subsume_rules(&mut canonical), 0);
        assert_eq!(canonical.len(), 2);
    }

    #[test]
    fn body_variable_can_extend_the_head_substitution() {
        let rules = rules(
            r#"
            pred p(agent, agent).
            pred h(agent).
            rule @src("a") h(?x) :- p(?x, ?y).
            rule @src("b") h(?a) :- p(?a, ?a).
            "#,
        );
        let mut canonical = canonicalize_rules(&rules);
        assert_eq!(subsume_rules(&mut canonical), 1);
        assert_eq!(canonical.len(), 1);
    }

    #[test]
    fn a_specific_head_does_not_subsumes_a_general_head() {
        let rules = rules(
            r#"
            pred p(agent).
            pred h(agent).
            rule @src("a") h(bob) :- p(?x).
            rule @src("b") h(?y) :- p(?y).
            "#,
        );
        let mut canonical = canonicalize_rules(&rules);
        assert_eq!(subsume_rules(&mut canonical), 0);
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
