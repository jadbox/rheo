//! S2.3(i): finite-domain factoring of a declared set.
//!
//! Given a declared finite set `members(y)` and a definition `head(y, value)`
//! attested for every member, the per-member claims are one quantified law
//! `head(?x, value) :- members(?x)` plus the member table. The factoring is
//! lossless on the factored subset: the law re-derives exactly the attested
//! claims (zero ledger diff), and a member that does not satisfy the law
//! refuses the whole generalization — there is no partial law.
//!
//! The law is validated through `Knowledge::propose_rule`, so a counterexample
//! or an unattested member is a refusal with its citation, never a silent
//! drop.

use crate::canonical::GroundAtom;
use crate::propose::RuleProposal;
use crate::reason::{Answer, Knowledge};
use crate::syntax::{Atom, Rule, Span, Term};

/// One factored law, its declared table, and the claims it re-derives.
#[derive(Clone, Debug)]
pub struct Factorization {
    pub law: Rule,
    /// The declared members, as attested ground facts.
    pub table: Vec<GroundAtom>,
    /// The conclusions the law derives from the table.
    pub derivations: Vec<GroundAtom>,
    /// The number of original claims the law re-derives.
    pub covered: usize,
    /// Members that do not satisfy the law; any refusal refuses the law.
    pub refusals: Vec<GroundAtom>,
}

impl Factorization {
    /// A factoring is lossless when every declared member is re-derived and
    /// nothing is refused. An empty set is not a law.
    /// Returns `true` when `self.refusals` is empty; `self.table` is not empty; `self.covered` is equal to `self.table.len()`.
    pub fn is_lossless(&self) -> bool {
        self.refusals.is_empty() && !self.table.is_empty() && self.covered == self.table.len()
    }

    /// The law in the surface syntax, with its declared table as facts.
    pub fn program(&self) -> String {
        let mut out = String::new();
        out.push_str(&self.law.head.pred);
        out.push_str("(?x");
        for arg in &self.law.head.args[1..] {
            if let Term::Const(constant) = arg {
                out.push_str(", ");
                out.push_str(constant);
            }
        }
        out.push_str(") :- ");
        out.push_str(&self.law.body[0].pred);
        out.push_str("(?x).\n");
        for member in &self.table {
            if let Some(value) = member.args.first() {
                out.push_str(&format!(
                    "fact @src(\"table\") {}({}).\n",
                    member.pred, value
                ));
            }
        }
        out
    }
}

/// Factor `head(?x, value) :- members(?x)` over every attested member.
pub fn factor(
    knowledge: &Knowledge,
    head: &str,
    value: &str,
    members: &str,
) -> Result<Factorization, String> {
    let law = Rule {
        head: Atom {
            pred: head.to_string(),
            args: vec![Term::Var("x".to_string()), Term::Const(value.to_string())],
            negated: false,
        },
        body: vec![Atom {
            pred: members.to_string(),
            args: vec![Term::Var("x".to_string())],
            negated: false,
        }],
        span: Span::at("factoring", 0),
        line: 0,
    };
    let witnesses = knowledge
        .query(&law.body[0])
        .map_err(|error| error.to_string())?;
    let table: Vec<GroundAtom> = witnesses
        .iter()
        .map(|witness| witness.atom.clone())
        .collect();
    let proposal = knowledge.propose_rule(&law)?;
    let derivations = table.iter().map(|member| derive(&law, member)).collect();
    Ok(match proposal {
        RuleProposal::Consistent { support } => Factorization {
            law,
            table,
            derivations,
            covered: support,
            refusals: Vec::new(),
        },
        RuleProposal::Rejected { counterexample } => Factorization {
            law,
            table,
            derivations: Vec::new(),
            covered: 0,
            refusals: vec![counterexample],
        },
        RuleProposal::Unattested { support, unknown } => Factorization {
            law,
            table,
            derivations: Vec::new(),
            covered: support,
            refusals: unknown,
        },
        RuleProposal::Vacuous => Factorization {
            law,
            table,
            derivations: Vec::new(),
            covered: 0,
            refusals: Vec::new(),
        },
    })
}

fn derive(law: &Rule, member: &GroundAtom) -> GroundAtom {
    let mut args = Vec::new();
    if let Some(value) = member.args.first() {
        args.push(value.clone());
    }
    for arg in &law.head.args[1..] {
        if let Term::Const(constant) = arg {
            args.push(constant.clone());
        }
    }
    GroundAtom::new(law.head.pred.clone(), args)
}

/// Re-derive the factored claims in a fresh knowledge built from the law and
/// the table. This is the zero-ledger-diff witness: every derivation is
/// `Proven`, and the set equals the original attested claims.
pub fn rederive(factorization: &Factorization) -> Result<Vec<GroundAtom>, String> {
    let mut source = String::new();
    source.push_str("sort x.\nsort c.\n");
    source.push_str(&format!("pred {}(x, c).\n", factorization.law.head.pred));
    source.push_str(&format!("pred {}(x).\n", factorization.law.body[0].pred));
    source.push_str("rule @src(\"factor\") ");
    source.push_str(&factorization.program());
    let program = crate::syntax::parse_program(&source).map_err(|error| error.to_string())?;
    let knowledge = crate::reason::evaluate(&program).map_err(|error| error.to_string())?;
    let mut out = Vec::new();
    for derivation in &factorization.derivations {
        if matches!(knowledge.answer(derivation), Answer::Proven { .. }) {
            out.push(derivation.clone());
        }
    }
    Ok(out)
}
