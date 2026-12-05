//! S4.2: one synthesis law, four decidable theories.
//!
//! The driver owns the contract and the verdict. A theory returns a proposal;
//! only this module decides whether it is `Live`, and the certificate records
//! the evidence. The table theory is the first through the driver; the e-graph,
//! join, and math theories join it without a second pipeline.

use crate::core_ir::CoreIR;
use crate::synthesis;
use crate::table::{Decision, Options, Tree};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theory {
    Table,
    EGraph,
    Join,
    Math,
}

impl Theory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::EGraph => "egraph",
            Self::Join => "join",
            Self::Math => "math",
        }
    }
}

/// The two axes, never one without the other: distinctions removed, and the
/// resource profile. A slice that removes lines but adds distinctions loses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measure {
    pub distinctions_before: usize,
    pub distinctions_after: usize,
    pub passes_before: u32,
    pub passes_after: u32,
    pub checks_before: usize,
    pub checks_after: usize,
}

impl Measure {
    pub fn distinctions_removed(&self) -> usize {
        self.distinctions_before
            .saturating_sub(self.distinctions_after)
    }
}

/// What the theory proved. Exhaustive enumerates the finite domain; compiled
/// runs the real compiler and kills every seeded mutant; replayed checks a
/// proof against the nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evidence {
    Exhaustive {
        classes: usize,
    },
    Compiled {
        cases: usize,
        mutants_killed: usize,
        mutants_total: usize,
    },
    Replayed {
        steps: usize,
    },
}

impl Evidence {
    pub fn is_live(&self) -> bool {
        match self {
            Self::Exhaustive { classes } => *classes > 0,
            Self::Compiled {
                mutants_killed,
                mutants_total,
                ..
            } => *mutants_total > 0 && mutants_killed == mutants_total,
            Self::Replayed { steps } => *steps > 0,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Exhaustive { classes } => format!("exhaustive {classes}"),
            Self::Compiled {
                cases,
                mutants_killed,
                mutants_total,
            } => format!("compiled {cases}, mutants {mutants_killed}/{mutants_total}"),
            Self::Replayed { steps } => format!("proof {steps}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Live(Evidence),
    Unknown { reason: String },
    Refused { phase: &'static str, why: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub theory: Theory,
    pub source: CoreIR,
    pub candidate: CoreIR,
    pub measure: Measure,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    pub theory: Theory,
    pub evidence: Evidence,
    /// The site's identity (the conditions, the collection pair, the guards).
    pub site: String,
    pub receipt: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Synthesis {
    pub proposal: Proposal,
    pub verdict: Verdict,
    pub certificate: Option<Certificate>,
}

impl Synthesis {
    pub fn live(&self) -> bool {
        matches!(self.verdict, Verdict::Live(_))
    }

    pub fn receipt(&self) -> String {
        let measure = &self.proposal.measure;
        format!(
            "{}: {} -> {} distinctions; checks {} -> {}; {}",
            self.proposal.theory.label(),
            measure.distinctions_before,
            measure.distinctions_after,
            measure.checks_before,
            measure.checks_after,
            match &self.verdict {
                Verdict::Live(evidence) => evidence.label(),
                Verdict::Unknown { reason } => format!("unknown: {reason}"),
                Verdict::Refused { phase, why } => format!("refused ({phase}): {why}"),
            }
        )
    }
}

/// The table theory through the driver: a finite branch cascade becomes its
/// minimum decision, proved by enumerating the cascade's own conditions.
pub fn table(source: &CoreIR, options: Options) -> Synthesis {
    let empty = Measure {
        distinctions_before: 0,
        distinctions_after: 0,
        passes_before: 0,
        passes_after: 0,
        checks_before: 0,
        checks_after: 0,
    };
    match synthesis::synthesize_cascade(source, options) {
        Ok(certificate) => {
            let after = decision_distinctions(&certificate.decision);
            let measure = Measure {
                distinctions_before: certificate.conditions.len(),
                distinctions_after: after,
                passes_before: 0,
                passes_after: 0,
                checks_before: certificate.original_checks,
                checks_after: certificate.optimized_checks,
            };
            let evidence = Evidence::Exhaustive {
                classes: certificate.classes.len(),
            };
            let live = evidence.is_live();
            Synthesis {
                proposal: Proposal {
                    theory: Theory::Table,
                    source: source.clone(),
                    candidate: certificate.core.clone(),
                    measure,
                },
                verdict: if live {
                    Verdict::Live(evidence.clone())
                } else {
                    Verdict::Unknown {
                        reason: "the table has no classes".to_string(),
                    }
                },
                certificate: Some(Certificate {
                    theory: Theory::Table,
                    evidence,
                    site: certificate.conditions.join(","),
                    receipt: format!("table: {}", certificate.receipt()),
                }),
            }
        }
        Err(error) => Synthesis {
            proposal: Proposal {
                theory: Theory::Table,
                source: source.clone(),
                candidate: source.clone(),
                measure: empty,
            },
            verdict: Verdict::Refused {
                phase: "cascade",
                why: error.to_string(),
            },
            certificate: None,
        },
    }
}

/// The conditions a decision actually tests, counted once. This is the
/// distinction basis, not the number of tests along a path.
fn decision_distinctions(decision: &Decision) -> usize {
    match decision {
        Decision::Ordered { order, .. } => order.len(),
        Decision::Tree(tree) => conditions(tree).len(),
    }
}

fn conditions(tree: &Tree) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    collect(tree, &mut out);
    out
}

fn collect<'a>(tree: &'a Tree, out: &mut BTreeSet<&'a str>) {
    if let Tree::Test(node) = tree {
        out.insert(node.condition.as_str());
        collect(&node.when_true, out);
        collect(&node.when_false, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cascade(arms: &[(&str, &str)], default: &str) -> CoreIR {
        let mut node = CoreIR::lit(default);
        for (condition, output) in arms.iter().rev() {
            node = CoreIR::branch(CoreIR::var(*condition), CoreIR::lit(*output), node);
        }
        node
    }

    #[test]
    fn the_table_theory_speaks_the_one_contract() {
        let source = cascade(&[("c", "Y"), ("a", "X"), ("b", "X")], "X");
        let synthesis = table(&source, Options::default());
        assert!(synthesis.live(), "{}", synthesis.receipt());
        assert_eq!(synthesis.proposal.theory, Theory::Table);
        assert_eq!(synthesis.proposal.measure.distinctions_before, 3);
        assert_eq!(synthesis.proposal.measure.distinctions_after, 1);
        assert_eq!(synthesis.proposal.measure.distinctions_removed(), 2);
        assert_eq!(synthesis.proposal.measure.checks_before, 14);
        assert_eq!(synthesis.proposal.measure.checks_after, 8);
        let certificate = synthesis.certificate.expect("certificate");
        assert_eq!(certificate.evidence, Evidence::Exhaustive { classes: 8 });
        assert!(certificate.receipt.contains("14 -> 8"), "{}", certificate.receipt);
    }

    #[test]
    fn a_non_cascade_is_refused_by_name() {
        let synthesis = table(&CoreIR::lit("x"), Options::default());
        assert!(!synthesis.live());
        assert!(matches!(
            synthesis.verdict,
            Verdict::Refused {
                phase: "cascade",
                ..
            }
        ));
        assert!(synthesis.certificate.is_none());
    }

    #[test]
    fn a_compiled_evidence_needs_every_mutant() {
        let live = Evidence::Compiled {
            cases: 4,
            mutants_killed: 2,
            mutants_total: 2,
        };
        assert!(live.is_live());
        let survivor = Evidence::Compiled {
            cases: 4,
            mutants_killed: 1,
            mutants_total: 2,
        };
        assert!(!survivor.is_live());
    }
}
