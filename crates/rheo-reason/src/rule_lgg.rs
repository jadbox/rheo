//! S2.1b: the Plotkin LGG over Horn clauses.
//!
//! `generalize(left, right)` returns the least general rule that specializes
//! back to both inputs. Predicates, arities, negation, and body length must
//! match; a differing constant or variable becomes one metavariable per
//! position, and each side keeps its own substitution. The pattern is a
//! proposal, never attested: the caller labels it.

use crate::syntax::{Atom, Rule, Term};
use std::collections::BTreeMap;

/// The shared rule pattern and the two substitutions that restore each input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleLgg {
    pub head: Atom,
    pub body: Vec<Atom>,
    left: BTreeMap<String, Term>,
    right: BTreeMap<String, Term>,
}

impl RuleLgg {
    /// The left rule the pattern specializes to.
    pub fn specialize_left(&self) -> (Atom, Vec<Atom>) {
        substitute(&self.head, &self.body, &self.left)
    }

    /// The right rule the pattern specializes to.
    pub fn specialize_right(&self) -> (Atom, Vec<Atom>) {
        substitute(&self.head, &self.body, &self.right)
    }

    /// The metavariables: the pattern's parameters.
    pub fn params(&self) -> usize {
        self.left.len()
    }
}

/// The LGG of two rules, or `None` when their shapes differ. A predicate,
/// arity, negation, or body length that does not match is not one skeleton.
pub fn generalize(left: &Rule, right: &Rule) -> Option<RuleLgg> {
    if left.head.pred != right.head.pred
        || left.head.args.len() != right.head.args.len()
        || left.head.negated != right.head.negated
        || left.body.len() != right.body.len()
    {
        return None;
    }
    for (a, b) in left.body.iter().zip(&right.body) {
        if a.pred != b.pred || a.args.len() != b.args.len() || a.negated != b.negated {
            return None;
        }
    }
    let mut left_map = BTreeMap::new();
    let mut right_map = BTreeMap::new();
    let mut seen: BTreeMap<(Term, Term), String> = BTreeMap::new();
    let mut next = 0usize;
    let head = pair_atom(
        &left.head,
        &right.head,
        &mut next,
        &mut left_map,
        &mut right_map,
        &mut seen,
    );
    let body = left
        .body
        .iter()
        .zip(&right.body)
        .map(|(a, b)| pair_atom(a, b, &mut next, &mut left_map, &mut right_map, &mut seen))
        .collect();
    Some(RuleLgg {
        head,
        body,
        left: left_map,
        right: right_map,
    })
}

fn pair_atom(
    left: &Atom,
    right: &Atom,
    next: &mut usize,
    left_map: &mut BTreeMap<String, Term>,
    right_map: &mut BTreeMap<String, Term>,
    seen: &mut BTreeMap<(Term, Term), String>,
) -> Atom {
    Atom {
        pred: left.pred.clone(),
        args: left
            .args
            .iter()
            .zip(&right.args)
            .map(|(a, b)| pair_term(a, b, next, left_map, right_map, seen))
            .collect(),
        negated: left.negated,
    }
}

fn pair_term(
    left: &Term,
    right: &Term,
    next: &mut usize,
    left_map: &mut BTreeMap<String, Term>,
    right_map: &mut BTreeMap<String, Term>,
    seen: &mut BTreeMap<(Term, Term), String>,
) -> Term {
    if left == right {
        return left.clone();
    }
    // The same pair of terms is one metavariable wherever it occurs, so a
    // repeated variable keeps its shared identity. Different pairs stay
    // distinct: a substitution may map both to the same source variable, but
    // one metavariable may not stand for two different pairs.
    if let Some(name) = seen.get(&(left.clone(), right.clone())) {
        return Term::Var(name.clone());
    }
    let name = format!("g{next}");
    *next += 1;
    left_map.insert(name.clone(), left.clone());
    right_map.insert(name.clone(), right.clone());
    seen.insert((left.clone(), right.clone()), name.clone());
    Term::Var(name)
}

fn substitute(head: &Atom, body: &[Atom], map: &BTreeMap<String, Term>) -> (Atom, Vec<Atom>) {
    let subst_atom = |atom: &Atom| Atom {
        pred: atom.pred.clone(),
        args: atom
            .args
            .iter()
            .map(|arg| match arg {
                Term::Var(name) if map.contains_key(name) => map[name].clone(),
                other => other.clone(),
            })
            .collect(),
        negated: atom.negated,
    };
    (subst_atom(head), body.iter().map(subst_atom).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::{Span, parse_atom};
    use std::sync::Arc;

    fn rule(head: &str, body: &[&str]) -> Rule {
        Rule {
            head: parse_atom(head).expect("head"),
            body: body
                .iter()
                .map(|atom| parse_atom(atom).expect("body atom"))
                .collect(),
            span: Span {
                source: Arc::from("test.rhl"),
                order: 0,
            },
            line: 1,
        }
    }

    fn as_text(head: &Atom, body: &[Atom]) -> String {
        let atom = |atom: &Atom| {
            let args = atom
                .args
                .iter()
                .map(|term| match term {
                    Term::Const(name) => name.clone(),
                    Term::Var(name) => format!("?{name}"),
                })
                .collect::<Vec<_>>()
                .join(",");
            format!("{}({args})", atom.pred)
        };
        if body.is_empty() {
            atom(head)
        } else {
            format!(
                "{} :- {}",
                atom(head),
                body.iter().map(atom).collect::<Vec<_>>().join(", ")
            )
        }
    }

    #[test]
    fn two_colors_generalize_to_one_rule_and_restore() {
        let left = rule("color(apple, red)", &[]);
        let right = rule("color(banana, yellow)", &[]);
        let lgg = generalize(&left, &right).expect("one color skeleton");
        assert_eq!(as_text(&lgg.head, &lgg.body), "color(?g0,?g1)");
        assert_eq!(lgg.params(), 2);
        let (head, body) = lgg.specialize_left();
        assert_eq!(as_text(&head, &body), as_text(&left.head, &left.body));
        let (head, body) = lgg.specialize_right();
        assert_eq!(as_text(&head, &body), as_text(&right.head, &right.body));
    }

    #[test]
    fn a_shared_variable_restores_its_own_rule() {
        let left = rule("parent(?x, ?y)", &["mother(?x, ?y)"]);
        let right = rule("parent(?a, ?b)", &["mother(?a, ?b)"]);
        let lgg = generalize(&left, &right).expect("one parent skeleton");
        assert_eq!(
            as_text(&lgg.head, &lgg.body),
            "parent(?g0,?g1) :- mother(?g0,?g1)"
        );
        let (head, body) = lgg.specialize_left();
        assert_eq!(as_text(&head, &body), as_text(&left.head, &left.body));
        let (head, body) = lgg.specialize_right();
        assert_eq!(as_text(&head, &body), as_text(&right.head, &right.body));
    }

    #[test]
    fn a_different_shape_is_refused() {
        let left = rule("color(apple, red)", &[]);
        let other = rule("shape(apple, round)", &[]);
        assert!(generalize(&left, &other).is_none());
        let body = rule("parent(?x, ?y)", &["mother(?x, ?y)"]);
        let father = rule("parent(?x, ?y)", &["father(?x, ?y)"]);
        assert!(generalize(&body, &father).is_none());
        let arity = rule("color(apple)", &[]);
        assert!(generalize(&left, &arity).is_none());
    }
}
