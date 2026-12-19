//! S2.1b: the Plotkin LGG over Horn clauses.
//!
//! `generalize(left, right)` returns the least general rule that specializes
//! back to both inputs. Predicates, arities, negation, and body length must
//! match; a differing constant or variable becomes one metavariable per
//! position, and each side keeps its own substitution. The pattern is a
//! proposal, never attested: the caller labels it.

use crate::order::{Distinction, DistinctionGrid};
use crate::syntax::{Atom, Rule, Term};
use std::collections::{BTreeMap, BTreeSet};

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

/// The shared pattern of a rule set and one row per rule. Each row binds the
/// pattern's metavariables to that rule's terms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleLggN {
    pub head: Atom,
    pub body: Vec<Atom>,
    pub rows: Vec<BTreeMap<String, Term>>,
}

impl RuleLggN {
    /// The rule a row specializes the pattern to.
    pub fn specialize(&self, row: usize) -> Option<(Atom, Vec<Atom>)> {
        self.rows
            .get(row)
            .map(|map| substitute(&self.head, &self.body, map))
    }

    /// The metavariables: the pattern's parameters.
    pub fn params(&self) -> usize {
        self.rows.first().map(|row| row.len()).unwrap_or(0)
    }
}

/// The LGG of two rules, or `None` when their shapes differ. A predicate,
/// arity, negation, or body length that does not match is not one skeleton.
pub fn generalize(left: &Rule, right: &Rule) -> Option<RuleLgg> {
    let all = generalize_all(&[left, right])?;
    let mut rows = all.rows.into_iter();
    let left_row = rows.next()?;
    let right_row = rows.next()?;
    Some(RuleLgg {
        head: all.head,
        body: all.body,
        left: left_row,
        right: right_row,
    })
}

/// The LGG of a set of rules, or `None` when their shapes differ. Every
/// predicate, arity, negation, and body length must match across the set.
pub fn generalize_all(rules: &[&Rule]) -> Option<RuleLggN> {
    let (first, rest) = rules.split_first()?;
    if rest.iter().any(|rule| !same_shape(first, rule)) {
        return None;
    }
    let mut rows = vec![BTreeMap::new(); rules.len()];
    let mut seen: BTreeMap<Vec<Term>, String> = BTreeMap::new();
    let mut next = 0usize;
    let head = Atom {
        pred: first.head.pred.clone(),
        args: (0..first.head.args.len())
            .map(|index| {
                let terms: Vec<Term> = rules
                    .iter()
                    .map(|rule| rule.head.args[index].clone())
                    .collect();
                pair_terms(&terms, &mut next, &mut rows, &mut seen)
            })
            .collect(),
        negated: first.head.negated,
    };
    let body = first
        .body
        .iter()
        .enumerate()
        .map(|(atom_index, atom)| Atom {
            pred: atom.pred.clone(),
            args: (0..atom.args.len())
                .map(|arg_index| {
                    let terms: Vec<Term> = rules
                        .iter()
                        .map(|rule| rule.body[atom_index].args[arg_index].clone())
                        .collect();
                    pair_terms(&terms, &mut next, &mut rows, &mut seen)
                })
                .collect(),
            negated: atom.negated,
        })
        .collect();
    Some(RuleLggN { head, body, rows })
}

fn same_shape(left: &Rule, right: &Rule) -> bool {
    left.head.pred == right.head.pred
        && left.head.args.len() == right.head.args.len()
        && left.head.negated == right.head.negated
        && left.body.len() == right.body.len()
        && left.body.iter().zip(&right.body).all(|(a, b)| {
            a.pred == b.pred && a.args.len() == b.args.len() && a.negated == b.negated
        })
}

fn pair_terms(
    terms: &[Term],
    next: &mut usize,
    rows: &mut [BTreeMap<String, Term>],
    seen: &mut BTreeMap<Vec<Term>, String>,
) -> Term {
    if terms.iter().all(|term| term == &terms[0]) {
        return terms[0].clone();
    }
    // Metavariables carry a leading `?`; parsed source variables never can, so
    // a source variable that happens to be named `g0` is not mistaken for one.
    if let Some(name) = seen.get(terms) {
        return Term::Var(name.clone());
    }
    let name = format!("?g{next}");
    *next += 1;
    seen.insert(terms.to_vec(), name.clone());
    for (row, term) in rows.iter_mut().zip(terms) {
        row.insert(name.clone(), term.clone());
    }
    Term::Var(name)
}

/// The shape of a rule: the head and body predicates with arity and sign.
/// Rules share an order only when their shapes match.
fn shape_label(head: &Atom, body: &[Atom]) -> String {
    let atom = |atom: &Atom| {
        format!(
            "{}{}/{}",
            if atom.negated { "!" } else { "" },
            atom.pred,
            atom.args.len()
        )
    };
    let body: Vec<String> = body.iter().map(atom).collect();
    format!("{}:-{}", atom(head), body.join(","))
}

fn pattern_grid(head: &Atom, body: &[Atom]) -> DistinctionGrid {
    let mut grid = DistinctionGrid::new();
    grid.insert(&[], "rule", false);
    let shape = shape_label(head, body);
    grid.insert(&["shape"], shape, true);
    let positions = std::iter::once((0usize, head)).chain(
        body.iter()
            .enumerate()
            .map(|(index, atom)| (index + 1, atom)),
    );
    for (atom_index, atom) in positions {
        for (arg_index, term) in atom.args.iter().enumerate() {
            let value = match term {
                Term::Const(name) => format!("const({name})"),
                Term::Var(name) => format!("var({name})"),
            };
            grid.insert_owned(
                vec!["shape".to_string(), format!("{atom_index}.{arg_index}")],
                value,
                true,
            );
        }
    }
    grid
}

/// Rooted positional atoms of a rule. A shared atom always includes the full
/// rule shape, so two rules share an atom only when their LGG is non-vacuous.
pub fn distinction_atoms(rule: &Rule) -> BTreeSet<String> {
    rule_grid(rule).atoms()
}

/// Lower a rule to the one distinction grid.
pub fn rule_grid(rule: &Rule) -> DistinctionGrid {
    pattern_grid(&rule.head, &rule.body)
}

impl Distinction for Rule {
    type Form = RuleLggN;
    type Key = (Atom, Vec<Atom>);

    fn key(&self) -> (Atom, Vec<Atom>) {
        (self.head.clone(), self.body.clone())
    }

    fn grid(&self) -> DistinctionGrid {
        rule_grid(self)
    }

    fn form_grid(form: &RuleLggN) -> DistinctionGrid {
        pattern_grid(&form.head, &form.body)
    }

    fn enfold(members: &[Rule]) -> Option<RuleLggN> {
        if members.len() < 2 {
            return None;
        }
        let refs: Vec<&Rule> = members.iter().collect();
        generalize_all(&refs)
    }

    fn unfold(form: &RuleLggN, member: &Rule) -> Option<Rule> {
        form.rows.iter().find_map(|row| {
            let (head, body) = substitute(&form.head, &form.body, row);
            (head == member.head && body == member.body).then(|| Rule {
                head,
                body,
                span: member.span.clone(),
                line: member.line,
            })
        })
    }

    fn is_vacuous(_form: &RuleLggN) -> bool {
        // A rule LGG shares at least the predicate skeleton, so it never
        // erases every distinction.
        false
    }

    fn differences(form: &RuleLggN) -> usize {
        form.params()
    }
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
                    Term::Var(name) if name.starts_with('?') => name.clone(),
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

    #[test]
    fn three_rules_fold_to_one_pattern_and_restore_a_table() {
        let left = rule("color(apple, red)", &[]);
        let middle = rule("color(banana, yellow)", &[]);
        let right = rule("color(cherry, red)", &[]);
        let lgg = generalize_all(&[&left, &middle, &right]).expect("one color skeleton");
        assert_eq!(lgg.rows.len(), 3);
        assert_eq!(as_text(&lgg.head, &lgg.body), "color(?g0,?g1)");
        for (index, input) in [&left, &middle, &right].iter().enumerate() {
            let (head, body) = lgg.specialize(index).expect("row");
            assert_eq!(as_text(&head, &body), as_text(&input.head, &input.body));
        }
        assert!(matches!(
            crate::order::highest(&[left.clone(), middle.clone(), right.clone()]),
            crate::order::Highest::Found(_)
        ));
    }

    #[test]
    fn a_source_variable_named_like_a_metavariable_is_not_rewritten() {
        let left = rule("color(?g0, apple)", &[]);
        let right = rule("color(?g0, banana)", &[]);
        let lgg = generalize(&left, &right).expect("shared first variable");
        assert_eq!(lgg.params(), 1, "only the second argument differs");
        let (head, body) = lgg.specialize_left();
        assert_eq!(as_text(&head, &body), "color(?g0,apple)");
        let (head, body) = lgg.specialize_right();
        assert_eq!(as_text(&head, &body), "color(?g0,banana)");
    }

    #[test]
    fn different_shapes_refuse_the_order() {
        let color = rule("color(apple, red)", &[]);
        let shape = rule("shape(apple, round)", &[]);
        match crate::order::highest(&[color, shape]) {
            crate::order::Highest::Refused(crate::order::Refusal::NoCommonForm { .. }) => {}
            other => panic!("expected a named refusal, got {other:?}"),
        }
    }
}
