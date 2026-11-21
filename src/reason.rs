//! The reasoner: a naive fixpoint closure over the fragment, with a proof DAG
//! and a three-way answer.
//!
//! This is the R1 scaffold, not the R1 gate. The matcher is a straightforward
//! join over the current fact set; semi-naive evaluation and tabling replace it
//! without changing the public `evaluate`/`answer` contract.

use crate::canonical::{GroundAtom, ground};
use crate::complex::{Complex, Tier};
use crate::proof::{NodeId, ProofGraph};
use crate::syntax::{Atom, Program, Term};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Stats {
    pub facts: usize,
    pub observed: usize,
    pub inferred: usize,
    pub rules: usize,
    pub iterations: usize,
    pub term_components: usize,
}

#[derive(Debug, Clone)]
pub struct Knowledge {
    pub complex: Complex,
    pub proofs: ProofGraph,
    pub stats: Stats,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Proven { tier: Tier, root: NodeId },
    Unknown { missing: GroundAtom },
    Contradiction { positive: NodeId, negative: NodeId },
}

impl Knowledge {
    /// Answer a ground query. The contradiction check is symmetric: a query for
    /// `p` or `!p` returns both proofs when both orientations exist.
    pub fn answer(&self, query: &GroundAtom) -> Answer {
        let positive = if query.negated {
            query.negated()
        } else {
            query.clone()
        };
        let negative = positive.negated();
        let positive_root = if self.complex.contains(&positive) {
            self.proofs.root(&positive)
        } else {
            None
        };
        let negative_root = if self.complex.contains(&negative) {
            self.proofs.root(&negative)
        } else {
            None
        };
        match (positive_root, negative_root) {
            (Some(positive), Some(negative)) => Answer::Contradiction { positive, negative },
            (Some(root), None) => Answer::Proven {
                tier: self.complex.get(&positive).expect("positive exists").tier,
                root,
            },
            (None, Some(root)) => Answer::Proven {
                tier: self.complex.get(&negative).expect("negative exists").tier,
                root,
            },
            (None, None) => Answer::Unknown {
                missing: query.clone(),
            },
        }
    }

    pub fn state_hash(&self) -> u64 {
        self.complex.state_hash()
    }

    pub fn proof_hash(&self) -> u64 {
        self.proofs.proof_hash()
    }
}

#[derive(Debug, Clone)]
struct Match {
    binding: BTreeMap<String, String>,
    premises: Vec<NodeId>,
}

/// Evaluate the program to a fixpoint. The closure is finite because the
/// fragment is function-free; the iteration bound is a guard against a future
/// extension that forgets that.
pub fn evaluate(program: &Program) -> Result<Knowledge, String> {
    let mut complex = Complex::new();
    let mut proofs = ProofGraph::new();

    for fact in &program.facts {
        let atom = ground(&fact.atom, &BTreeMap::new())
            .ok_or_else(|| format!("fact `{}` is not ground", fact.atom.pred))?;
        complex.insert(atom.clone(), Tier::Observed, fact.span.clone());
        proofs.add_fact(atom, fact.span.clone());
    }

    let mut iterations = 0usize;
    loop {
        let mut added = 0usize;
        for (rule_index, rule) in program.rules.iter().enumerate() {
            let matches = match_body(&rule.body, &complex, &proofs)?;
            for matched in matches {
                let head = ground(&rule.head, &matched.binding)
                    .ok_or_else(|| format!("rule #{} head is not ground", rule_index))?;
                if complex.contains(&head) {
                    continue;
                }
                complex.insert(head.clone(), Tier::Inferred, rule.span.clone());
                proofs.add_rule(head, rule_index, matched.premises, rule.span.clone());
                added += 1;
            }
        }
        iterations += 1;
        if added == 0 {
            break;
        }
        if iterations > 10_000 {
            return Err("closure did not converge after 10000 iterations".to_string());
        }
    }

    proofs.verify()?;
    let term_components = complex.term_graph()?.component_count();
    let observed = complex.observed_count();
    let inferred = complex.inferred_count();
    let stats = Stats {
        facts: complex.len(),
        observed,
        inferred,
        rules: program.rules.len(),
        iterations,
        term_components,
    };
    Ok(Knowledge {
        complex,
        proofs,
        stats,
    })
}

fn match_body(body: &[Atom], complex: &Complex, proofs: &ProofGraph) -> Result<Vec<Match>, String> {
    let mut matches = vec![Match {
        binding: BTreeMap::new(),
        premises: Vec::new(),
    }];
    for atom in body {
        if atom.negated {
            return Err("negated body literals are not implemented in v0.1".to_string());
        }
        let mut next = Vec::new();
        for current in &matches {
            for (fact, _) in complex.iter() {
                if fact.negated {
                    continue;
                }
                let Some(binding) = unify(atom, fact, &current.binding) else {
                    continue;
                };
                let node = proofs
                    .root(fact)
                    .ok_or_else(|| format!("no proof root for `{}`", fact.key()))?;
                let mut premises = current.premises.clone();
                premises.push(node);
                next.push(Match { binding, premises });
            }
        }
        matches = next;
        if matches.is_empty() {
            break;
        }
    }
    Ok(matches)
}

fn unify(
    pattern: &Atom,
    fact: &GroundAtom,
    binding: &BTreeMap<String, String>,
) -> Option<BTreeMap<String, String>> {
    if pattern.pred != fact.pred || pattern.args.len() != fact.args.len() {
        return None;
    }
    let mut out = binding.clone();
    for (term, value) in pattern.args.iter().zip(&fact.args) {
        match term {
            Term::Const(name) => {
                if name != value {
                    return None;
                }
            }
            Term::Var(name) => match out.get(name) {
                Some(existing) if existing != value => return None,
                Some(_) => {}
                None => {
                    out.insert(name.clone(), value.clone());
                }
            },
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse_program;

    const PROGRAM: &str = r#"
        sort agent.
        sort document.
        pred possess(agent, artifact).
        pred unsigned(document).
        pred sign(agent, document).

        fact @src("ch2:p03") possess(bob, seal).
        fact @src("ch1:p14") unsigned(treaty).
        rule @src("ch2:p08") sign(?a, ?d) :- possess(?a, seal), unsigned(?d).
    "#;

    #[test]
    fn derives_the_expected_head() {
        let program = parse_program(PROGRAM).unwrap();
        let knowledge = evaluate(&program).unwrap();
        let query = crate::canonical::GroundAtom::new(
            "sign",
            vec!["bob".to_string(), "treaty".to_string()],
        );
        match knowledge.answer(&query) {
            Answer::Proven { tier, root } => {
                assert_eq!(tier, Tier::Inferred);
                let text = knowledge.proofs.render(root);
                assert!(text.contains("possess(bob,seal)"));
                assert!(text.contains("unsigned(treaty)"));
            }
            other => panic!("expected a proof, got {other:?}"),
        }
    }

    #[test]
    fn unknown_when_the_body_is_missing() {
        let program = parse_program(PROGRAM).unwrap();
        let knowledge = evaluate(&program).unwrap();
        let query = crate::canonical::GroundAtom::new(
            "sign",
            vec!["alice".to_string(), "treaty".to_string()],
        );
        assert!(matches!(knowledge.answer(&query), Answer::Unknown { .. }));
    }

    #[test]
    fn contradiction_needs_both_orientations() {
        let input = r#"
            pred p(agent).
            fact @src("a") p(bob).
            fact @src("b") !p(bob).
        "#;
        let program = parse_program(input).unwrap();
        let knowledge = evaluate(&program).unwrap();
        let query = crate::canonical::GroundAtom::new("p", vec!["bob".to_string()]);
        assert!(matches!(
            knowledge.answer(&query),
            Answer::Contradiction { .. }
        ));
    }

    #[test]
    fn observed_facts_keep_their_tier() {
        let program = parse_program(PROGRAM).unwrap();
        let knowledge = evaluate(&program).unwrap();
        let query = crate::canonical::GroundAtom::new(
            "possess",
            vec!["bob".to_string(), "seal".to_string()],
        );
        match knowledge.answer(&query) {
            Answer::Proven { tier, .. } => assert_eq!(tier, Tier::Observed),
            other => panic!("expected observed, got {other:?}"),
        }
    }

    #[test]
    fn evaluation_is_deterministic() {
        let program = parse_program(PROGRAM).unwrap();
        let first = evaluate(&program).unwrap();
        let second = evaluate(&program).unwrap();
        assert_eq!(first.state_hash(), second.state_hash());
        assert_eq!(first.proof_hash(), second.proof_hash());
    }
}
