//! S4.2: one synthesis law, four decidable theories.
//!
//! The driver owns the contract and the verdict. A theory returns a proposal;
//! only this module decides whether it is `Live`, and one certificate enum
//! records the evidence. The table and e-graph theories are the first two
//! through the driver; join and math land with their own witnesses.

use crate::core_ir::CoreIR;
use crate::egraph::{self, Guards};
use crate::refine::{profile, RealizationForm, ResourceProfile};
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

/// The change in resource shape. A hash join trades comparisons for space, so
/// a single scalar would hide the trade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CostDelta {
    Asymptotic {
        before: ResourceProfile,
        after: ResourceProfile,
    },
    DecisionChecks {
        before: usize,
        after: usize,
        max_after: usize,
    },
    SpaceForTime {
        passes: (u32, u32),
        space: (u32, u32),
    },
    DeadGuardRemoved {
        count: usize,
    },
    CanonicalNormalization,
}

impl CostDelta {
    pub fn label(&self) -> String {
        match self {
            Self::Asymptotic { before, after } => format!(
                "passes {} -> {}, comparisons {:?} -> {:?}, space {:?} -> {:?}",
                before.passes,
                after.passes,
                before.comparisons,
                after.comparisons,
                before.extra_space,
                after.extra_space
            ),
            Self::DecisionChecks {
                before,
                after,
                max_after,
            } => format!("checks {before} -> {after} (max {max_after})"),
            Self::SpaceForTime { passes, space } => format!(
                "passes {} -> {}, space {} -> {}",
                passes.0, passes.1, space.0, space.1
            ),
            Self::DeadGuardRemoved { count } => format!("dead guards removed {count}"),
            Self::CanonicalNormalization => "canonical normalization".to_string(),
        }
    }
}

/// One condition the theory had to discharge. A failed obligation is a
/// refusal, never a `Live`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obligation {
    pub name: &'static str,
    pub proved: bool,
}

/// What the theory proved. Exhaustive enumerates the finite domain; compiled
/// runs the real compiler and kills every seeded mutant; proof-grid replays a
/// proof and runs a pure finite grid.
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
    ProofGrid {
        steps: usize,
        cases: usize,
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
            Self::ProofGrid { steps, cases } => *steps > 0 && *cases > 0,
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
            Self::ProofGrid { steps, cases } => format!("proof {steps}, grid {cases}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Live(Evidence),
    Unknown {
        reason: String,
    },
    Refused {
        phase: &'static str,
        why: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub theory: Theory,
    pub source: CoreIR,
    pub candidate: CoreIR,
    pub measure: Measure,
    pub cost: CostDelta,
    pub obligations: Vec<Obligation>,
}

/// The one certificate enum. Each theory's witness is an audit record; the
/// theory's own proof (a table's enumeration, an e-graph replay) runs before
/// the witness is minted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Certificate {
    Table(TableWitness),
    EGraph(EGraphWitness),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableWitness {
    pub site: String,
    pub classes: usize,
    pub conditions: usize,
    pub checks_before: usize,
    pub checks_after: usize,
    pub max_checks: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EGraphWitness {
    pub site: String,
    pub proof_steps: usize,
    pub checked: usize,
    pub realization: String,
    pub obligations: Vec<Obligation>,
}

impl Certificate {
    pub fn theory(&self) -> Theory {
        match self {
            Self::Table(_) => Theory::Table,
            Self::EGraph(_) => Theory::EGraph,
        }
    }

    pub fn receipt(&self) -> String {
        match self {
            Self::Table(witness) => format!(
                "table {}; {} conditions, {} classes; checks {} -> {}",
                witness.site,
                witness.conditions,
                witness.classes,
                witness.checks_before,
                witness.checks_after
            ),
            Self::EGraph(witness) => format!(
                "egraph {}; proof {}, grid {}; {}",
                witness.site, witness.proof_steps, witness.checked, witness.realization
            ),
        }
    }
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
            "{}: {} -> {} distinctions; passes {} -> {}; cost: {}; {}",
            self.proposal.theory.label(),
            measure.distinctions_before,
            measure.distinctions_after,
            measure.passes_before,
            measure.passes_after,
            self.proposal.cost.label(),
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
            let witness = TableWitness {
                site: certificate.conditions.join(","),
                classes: certificate.classes.len(),
                conditions: certificate.conditions.len(),
                checks_before: certificate.original_checks,
                checks_after: certificate.optimized_checks,
                max_checks: certificate.max_checks,
            };
            let live = evidence.is_live();
            Synthesis {
                proposal: Proposal {
                    theory: Theory::Table,
                    source: source.clone(),
                    candidate: certificate.core.clone(),
                    measure,
                    cost: CostDelta::DecisionChecks {
                        before: certificate.original_checks,
                        after: certificate.optimized_checks,
                        max_after: certificate.max_checks,
                    },
                    obligations: Vec::new(),
                },
                verdict: if live {
                    Verdict::Live(evidence)
                } else {
                    Verdict::Unknown {
                        reason: "the table has no classes".to_string(),
                    }
                },
                certificate: Some(Certificate::Table(witness)),
            }
        }
        Err(error) => Synthesis {
            proposal: Proposal {
                theory: Theory::Table,
                source: source.clone(),
                candidate: source.clone(),
                measure: empty_measure(),
                cost: CostDelta::CanonicalNormalization,
                obligations: Vec::new(),
            },
            verdict: Verdict::Refused {
                phase: "cascade",
                why: error.to_string(),
            },
            certificate: None,
        },
    }
}

/// The e-graph theory through the driver: `first(sort_by(xs, key))` becomes
/// `argmin(xs, key)` when the stable-sort, pure-key, and order-unobserved
/// obligations hold. The proof replays and the pure grid checks the argmin.
pub fn egraph_site(collection: &str, key: &str, guards: Guards) -> Synthesis {
    let source = CoreIR::app(
        "first",
        vec![CoreIR::app(
            "sort_by",
            vec![CoreIR::place(collection), CoreIR::lit(key)],
        )],
    );
    let candidate = CoreIR::app(
        "argmin",
        vec![CoreIR::place(collection), CoreIR::lit(key)],
    );
    let obligations = vec![
        Obligation {
            name: "stable_sort",
            proved: guards.stable_sort,
        },
        Obligation {
            name: "pure_key",
            proved: guards.pure_key,
        },
        Obligation {
            name: "order_unobserved",
            proved: guards.order_unobserved,
        },
    ];
    let before = profile(RealizationForm::SortThenFirst);
    let after = profile(RealizationForm::SingleScanMin);
    match egraph::sort_then_first_site(collection, key, guards) {
        Some(certificate) => {
            let evidence = Evidence::ProofGrid {
                steps: certificate.proof_steps,
                cases: certificate.checked,
            };
            let live = evidence.is_live();
            let measure = Measure {
                distinctions_before: 2,
                distinctions_after: 1,
                passes_before: before.passes,
                passes_after: after.passes,
                checks_before: 0,
                checks_after: 0,
            };
            let witness = EGraphWitness {
                site: format!("{collection} sort_by {key}"),
                proof_steps: certificate.proof_steps,
                checked: certificate.checked,
                realization: certificate.realization,
                obligations: obligations.clone(),
            };
            Synthesis {
                proposal: Proposal {
                    theory: Theory::EGraph,
                    source,
                    candidate,
                    measure,
                    cost: CostDelta::Asymptotic { before, after },
                    obligations,
                },
                verdict: if live {
                    Verdict::Live(evidence)
                } else {
                    Verdict::Unknown {
                        reason: "the e-graph proof is empty".to_string(),
                    }
                },
                certificate: Some(Certificate::EGraph(witness)),
            }
        }
        None => Synthesis {
            proposal: Proposal {
                theory: Theory::EGraph,
                candidate: source.clone(),
                source,
                measure: empty_measure(),
                cost: CostDelta::Asymptotic { before, after },
                obligations,
            },
            verdict: Verdict::Refused {
                phase: "egraph",
                why: "the site has no proof or a failed obligation".to_string(),
            },
            certificate: None,
        },
    }
}

fn empty_measure() -> Measure {
    Measure {
        distinctions_before: 0,
        distinctions_after: 0,
        passes_before: 0,
        passes_after: 0,
        checks_before: 0,
        checks_after: 0,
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
    use crate::core_ir::CoreIR;

    fn cascade(arms: &[(&str, &str)], default: &str) -> CoreIR {
        let mut node = CoreIR::lit(default);
        for (condition, output) in arms.iter().rev() {
            node = CoreIR::branch(CoreIR::var(*condition), CoreIR::lit(*output), node);
        }
        node
    }

    fn guards() -> Guards {
        Guards {
            stable_sort: true,
            pure_key: true,
            order_unobserved: true,
            pure_source: true,
        }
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
        assert!(matches!(
            &synthesis.proposal.cost,
            CostDelta::DecisionChecks {
                before: 14,
                after: 8,
                ..
            }
        ));
        let certificate = synthesis.certificate.expect("certificate");
        assert!(matches!(certificate, Certificate::Table(_)));
        assert_eq!(certificate.theory(), Theory::Table);
        assert!(certificate.receipt().contains("14 -> 8"), "{}", certificate.receipt());
    }

    #[test]
    fn the_egraph_theory_speaks_the_one_contract() {
        let synthesis = egraph_site("candidates", "|x| *x", guards());
        assert!(synthesis.live(), "{}", synthesis.receipt());
        assert_eq!(synthesis.proposal.theory, Theory::EGraph);
        assert_eq!(synthesis.proposal.measure.distinctions_before, 2);
        assert_eq!(synthesis.proposal.measure.distinctions_after, 1);
        assert_eq!(synthesis.proposal.measure.passes_before, 1);
        assert_eq!(synthesis.proposal.measure.passes_after, 1);
        assert!(synthesis.proposal.obligations.iter().all(|o| o.proved));
        match &synthesis.proposal.cost {
            CostDelta::Asymptotic { before, after } => {
                assert_eq!(before.comparisons, crate::refine::Cost::NLogN);
                assert_eq!(after.comparisons, crate::refine::Cost::Linear);
                assert_eq!(before.extra_space, crate::refine::Cost::Linear);
                assert_eq!(after.extra_space, crate::refine::Cost::Const);
            }
            other => panic!("expected an asymptotic cost, got {other:?}"),
        }
        let certificate = synthesis.certificate.expect("certificate");
        assert!(matches!(certificate, Certificate::EGraph(_)));
        assert_eq!(certificate.theory(), Theory::EGraph);
        assert!(certificate.receipt().contains("proof"), "{}", certificate.receipt());
    }

    #[test]
    fn a_failed_egraph_obligation_refuses() {
        let refused = Guards {
            stable_sort: false,
            ..guards()
        };
        let synthesis = egraph_site("candidates", "|x| *x", refused);
        assert!(!synthesis.live());
        assert!(matches!(
            synthesis.verdict,
            Verdict::Refused {
                phase: "egraph",
                ..
            }
        ));
        assert!(synthesis.certificate.is_none());
        assert!(
            synthesis
                .proposal
                .obligations
                .iter()
                .any(|o| o.name == "stable_sort" && !o.proved)
        );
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
