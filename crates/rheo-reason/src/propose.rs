//! S2.3(ii): inductive rule proposal with a counterexample scan.
//!
//! A candidate `P(?x) :- C(?x)` is never an assertion. The scan reads every
//! attested `C(y)` and asks `P(y)`:
//!
//! - proven: support;
//! - contradicted: a counterexample rejects the rule immediately;
//! - unknown: an unattested case, surfaced as an explicit query and never
//!   inferred.
//!
//! Only a rule whose every attested `C(y)` proves `P(y)` is returned as
//! [`RuleProposal::Consistent`], and even that is a proposal: it is never
//! admitted to the base `Knowledge` and never upgrades above `Hypothesized`
//! (decision 0029). The slice is deliberately one positive body atom sharing
//! one variable with the head; a constant, a second atom, or a negation is a
//! named refusal, not a guess.

use crate::canonical::GroundAtom;
use crate::reason::{Answer, Knowledge};
use crate::syntax::{Rule, Term};

/// The result of scanning a candidate rule against the attested closure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleProposal {
    /// Every attested `C(y)` proves `P(y)`; the rule is a proposal only.
    Consistent { support: usize },
    /// An attested `C(y)` is contradicted for `P`; the rule is rejected.
    Rejected { counterexample: GroundAtom },
    /// Some attested `C(y)` has no `P(y)` evidence; the rule is not proposed.
    Unattested {
        support: usize,
        unknown: Vec<GroundAtom>,
    },
    /// No `C(y)` is attested; a vacuous rule is not proposed.
    Vacuous,
}

impl RuleProposal {
    /// True only for a fully attested proposal. A `Consistent` proposal is
    /// still `Hypothesized`; this predicate does not admit it.
    /// Returns `true` when `matches!(self, Self::Consistent { .. })`.
    pub fn is_consistent(&self) -> bool {
        matches!(self, Self::Consistent { .. })
    }
}

impl Knowledge {
    /// Scan `P(?x) :- C(?x)` over every attested `C(y)`.
    ///
    /// The scan is the S2.3(ii) gate: a counterexample rejects immediately; an
    /// unattested `P(y)` is an explicit `Unknown`, never an inference; only a
    /// rule whose every `C(y)` proves `P(y)` is a `Consistent` proposal.
    pub fn propose_rule(&self, rule: &Rule) -> Result<RuleProposal, String> {
        let body = match rule.body.as_slice() {
            [body] if !body.negated => body,
            _ => return Err("a proposal is one positive body atom".to_string()),
        };
        if rule.head.negated {
            return Err("a proposal head is positive".to_string());
        }
        // The head is the shared variable followed by constants: `def(?x, mammal)`
        // is one law over the first argument, and the constant is part of the
        // conclusion, not a join.
        let head_var = match rule.head.args.as_slice() {
            [Term::Var(name), rest @ ..]
                if rest.iter().all(|term| matches!(term, Term::Const(_))) =>
            {
                name
            }
            _ => {
                return Err(
                    "the head is one variable argument followed by constants".to_string(),
                );
            }
        };
        match body.args.as_slice() {
            [Term::Var(name)] if name == head_var => {}
            _ => {
                return Err(
                    "the body is one variable argument, shared with the head".to_string(),
                );
            }
        }
        let witnesses = self.query(body).map_err(|error| error.to_string())?;
        if witnesses.is_empty() {
            return Ok(RuleProposal::Vacuous);
        }
        let mut support = 0usize;
        let mut unknown = Vec::new();
        for witness in witnesses {
            let Some(value) = witness.atom.args.first() else {
                continue;
            };
            let mut args = vec![value.clone()];
            for arg in &rule.head.args[1..] {
                if let Term::Const(constant) = arg {
                    args.push(constant.clone());
                }
            }
            let query = GroundAtom::new(rule.head.pred.clone(), args);
            match self.answer(&query) {
                Answer::Proven { .. } => support += 1,
                Answer::Contradiction { .. } => {
                    return Ok(RuleProposal::Rejected {
                        counterexample: query,
                    });
                }
                // A lone negative fact is not a contradiction: \`answer(p)\` is
                // \`Unknown\` when only \`!p\` is present, so the negative orientation
                // is the counterexample check.
                Answer::Unknown { .. } => {
                    let mut negative = query.clone();
                    negative.negated = true;
                    if matches!(self.answer(&negative), Answer::Proven { .. }) {
                        return Ok(RuleProposal::Rejected {
                            counterexample: query,
                        });
                    }
                    unknown.push(query);
                }
            }
        }
        if unknown.is_empty() {
            Ok(RuleProposal::Consistent { support })
        } else {
            Ok(RuleProposal::Unattested { support, unknown })
        }
    }
}
