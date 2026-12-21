//! S4.2: one synthesis law, four decidable theories.
//!
//! The driver owns the contract and the verdict. A theory returns a proposal;
//! only this module decides whether it is `Live`, and one certificate enum
//! records the evidence. The table and e-graph theories are the first two
//! through the driver; join and math land with their own witnesses.

use crate::core_ir::{CoreIR, Node};
use crate::egraph::{self, Guards};
use crate::refine::{Cost, RealizationForm, ResourceProfile, profile};
use crate::synthesis;
use crate::table::{Decision, Options, Tree};
use rheo_math::exact::{format_exact, parse as parse_exact};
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
    /// The theory's obligations are discharged; the compiled differential is
    /// the adapter's second layer.
    Obligations {
        proved: usize,
        total: usize,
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
            Self::Obligations { proved, total } => *total > 0 && proved == total,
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
            Self::Obligations { proved, total } => format!("obligations {proved}/{total}"),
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
    /// The reader-minted site name (a function, a key pair, a subject). The
    /// engine carries an id; it never branches on an adapter's syntax.
    pub site: String,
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
    Join(JoinWitness),
    Math(MathWitness),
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

/// The join body: a count of matching pairs, or a push of a projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinBody {
    Count,
    Push,
    /// A first-match lookup: build one index over the inner collection, then
    /// probe it per outer key. The first element in source order wins, so the
    /// probe is an `entry(..).or_insert(..)`, never a last-wins `insert`.
    First,
}

impl JoinBody {
    pub fn label(self) -> &'static str {
        match self {
            Self::Count => "count",
            Self::Push => "push",
            Self::First => "first",
        }
    }
}

/// The join site: two loops, one equality key, and a count or push body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinShape {
    pub left: String,
    pub right: String,
    pub left_key: String,
    pub right_key: String,
    /// A pure residual over the two binders, e.g. `!scopes.contains(...)`.
    pub residual: Option<String>,
    pub body: JoinBody,
    /// The pushed expression for a `Push` body.
    pub projection: Option<String>,
}

/// The six obligations a join site must discharge. The adapter that reads
/// the loops mints them; the driver only records them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JoinGuards {
    pub independent_inner: bool,
    pub pure_keys: bool,
    pub total_key_eq: bool,
    pub no_aliasing_mutation: bool,
    pub no_control_escape: bool,
    pub order_preserving_probe: bool,
}

impl JoinGuards {
    pub fn all(self) -> bool {
        self.independent_inner
            && self.pure_keys
            && self.total_key_eq
            && self.no_aliasing_mutation
            && self.no_control_escape
            && self.order_preserving_probe
    }
}

/// One affine guard on a subject: `energy >= 1.8`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardOp {
    Ge,
    Gt,
    Le,
    Lt,
}

impl GuardOp {
    pub fn text(self) -> &'static str {
        match self {
            Self::Ge => ">=",
            Self::Gt => ">",
            Self::Le => "<=",
            Self::Lt => "<",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guard {
    pub op: GuardOp,
    pub bound: String,
}

/// The connective that joins the two guards. `And` keeps the stronger guard;
/// `Or` keeps the weaker one (a disjunct that implies the other is dead).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GuardJoin {
    #[default]
    And,
    Or,
}

impl GuardJoin {
    pub fn text(self) -> &'static str {
        match self {
            Self::And => "and",
            Self::Or => "or",
        }
    }
}

/// Two guards on one subject. If one implies the other, one is a dead
/// distinction and the exact rationals are the witness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MathShape {
    pub subject: String,
    pub first: Guard,
    pub second: Guard,
    pub join: GuardJoin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MathWitness {
    pub site: String,
    /// The kept guard in exact canonical form (the proof).
    pub kept: String,
    /// The removed guard in exact canonical form (the proof).
    pub removed: String,
    /// The kept guard in the source's own spelling (the writer).
    pub kept_source: String,
    /// The removed guard in the source's own spelling.
    pub removed_source: String,
    pub witness: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinWitness {
    pub site: String,
    pub key: (String, String),
    pub body: &'static str,
    pub residual: Option<String>,
    pub obligations: Vec<Obligation>,
}

impl Certificate {
    pub fn theory(&self) -> Theory {
        match self {
            Self::Table(_) => Theory::Table,
            Self::EGraph(_) => Theory::EGraph,
            Self::Join(_) => Theory::Join,
            Self::Math(_) => Theory::Math,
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
            Self::Join(witness) => format!(
                "join {}; {} = {}; body {}{}; obligations {}/{}",
                witness.site,
                witness.key.0,
                witness.key.1,
                witness.body,
                witness
                    .residual
                    .as_deref()
                    .map(|residual| format!(", residual {residual}"))
                    .unwrap_or_default(),
                witness.obligations.iter().filter(|o| o.proved).count(),
                witness.obligations.len()
            ),
            Self::Math(witness) => format!(
                "math {}; kept {}; removed {}; {}",
                witness.site, witness.kept, witness.removed, witness.witness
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

    /// The one gate an applier must pass before it emits: a `Live` verdict and
    /// a certificate of the theory the proposal names. A live synthesis with no
    /// certificate, or a certificate of another theory, is a named refusal.
    pub fn certified(&self, theory: Theory) -> Result<&Certificate, String> {
        if !self.live() {
            return Err(format!("the synthesis is not live: {}", self.receipt()));
        }
        let Some(certificate) = &self.certificate else {
            return Err(format!(
                "the synthesis has no certificate: {}",
                self.receipt()
            ));
        };
        if certificate.theory() != theory || self.proposal.theory != theory {
            return Err(format!(
                "the certificate is {}, not {}",
                certificate.theory().label(),
                theory.label()
            ));
        }
        Ok(certificate)
    }

    pub fn receipt(&self) -> String {
        let measure = &self.proposal.measure;
        format!(
            "{} {}: {} -> {} distinctions; passes {} -> {}; cost: {}; {}",
            self.proposal.theory.label(),
            self.proposal.site,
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
                    site: certificate.conditions.join(","),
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
                site: "cascade".to_string(),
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
    let candidate = CoreIR::app("argmin", vec![CoreIR::place(collection), CoreIR::lit(key)]);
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
                    site: format!("{collection} sort_by {key}"),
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
                site: format!("{collection} sort_by {key}"),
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

/// The join theory through the driver: two nested loops with one equality key
/// and a count body become an inner-build/outer-probe join. The six obligations
/// are the engine's `Live`; the compiled 225-case differential is the adapter's
/// second layer.
pub fn join_site(shape: &JoinShape, guards: JoinGuards) -> Synthesis {
    let source = CoreIR::seq(vec![
        CoreIR::app("for_each", vec![CoreIR::place(shape.left.clone())]),
        CoreIR::app("for_each", vec![CoreIR::place(shape.right.clone())]),
        CoreIR::app(
            "count_if",
            vec![CoreIR::app(
                "eq",
                vec![
                    CoreIR::place(shape.left_key.clone()),
                    CoreIR::place(shape.right_key.clone()),
                ],
            )],
        ),
    ]);
    let index = CoreIR::app(
        "index_by",
        vec![
            CoreIR::place(shape.right.clone()),
            CoreIR::lit(shape.right_key.clone()),
        ],
    );
    let mut probe_args = vec![
        CoreIR::place(shape.left.clone()),
        CoreIR::lit(shape.left_key.clone()),
        CoreIR::var("__index"),
    ];
    if let Some(residual) = &shape.residual {
        probe_args.push(CoreIR::lit(residual.clone()));
    }
    let probe = CoreIR::app("probe_join", probe_args);
    let body = match shape.body {
        JoinBody::Count => CoreIR::app("count", vec![probe]),
        JoinBody::Push => CoreIR::app(
            "push",
            vec![
                probe,
                CoreIR::lit(shape.projection.clone().unwrap_or_default()),
            ],
        ),
        JoinBody::First => CoreIR::app("first_match", vec![probe]),
    };
    let candidate = CoreIR {
        node: Node::Let {
            name: "__index".to_string(),
            value: Box::new(index),
            body: Box::new(body),
        },
        span: None,
    };
    let obligations: Vec<Obligation> = [
        ("independent_inner", guards.independent_inner),
        ("pure_keys", guards.pure_keys),
        ("total_key_eq", guards.total_key_eq),
        ("no_aliasing_mutation", guards.no_aliasing_mutation),
        ("no_control_escape", guards.no_control_escape),
        ("order_preserving_probe", guards.order_preserving_probe),
    ]
    .iter()
    .map(|(name, proved)| Obligation {
        name,
        proved: *proved,
    })
    .collect();
    let before = ResourceProfile {
        passes: 1,
        comparisons: Cost::Quad,
        allocs: Cost::Const,
        extra_space: Cost::Const,
    };
    let after = ResourceProfile {
        passes: 1,
        comparisons: Cost::Linear,
        allocs: Cost::Const,
        extra_space: Cost::Linear,
    };
    let evidence = Evidence::Obligations {
        proved: obligations.iter().filter(|o| o.proved).count(),
        total: obligations.len(),
    };
    // Both the count and the push plan are certified: the six obligations
    // prove the inner loop is independent, the keys are pure and total, no
    // collection is mutated, no control escapes, and the probe preserves the
    // source order. The compiled differential is the adapter's second layer.
    let supported = matches!(
        shape.body,
        JoinBody::Count | JoinBody::Push | JoinBody::First
    );
    let live = supported && evidence.is_live();
    let witness = JoinWitness {
        site: format!("{} join {}", shape.left, shape.right),
        key: (shape.left_key.clone(), shape.right_key.clone()),
        body: shape.body.label(),
        residual: shape.residual.clone(),
        obligations: obligations.clone(),
    };
    Synthesis {
        proposal: Proposal {
            theory: Theory::Join,
            site: format!("{} join {}", shape.left, shape.right),
            source,
            candidate,
            measure: Measure {
                distinctions_before: 2,
                distinctions_after: 1,
                passes_before: 1,
                passes_after: 1,
                checks_before: 0,
                checks_after: 0,
            },
            cost: CostDelta::Asymptotic { before, after },
            obligations,
        },
        verdict: if live {
            Verdict::Live(evidence)
        } else if !supported {
            Verdict::Unknown {
                reason: "the push join compiled gate is not landed".to_string(),
            }
        } else {
            Verdict::Refused {
                phase: "join",
                why: "a join obligation is not discharged".to_string(),
            }
        },
        certificate: live.then_some(Certificate::Join(witness)),
    }
}

/// The math theory through the driver: two guards on one subject where one
/// implies the other. The witness is the exact rational comparison; no float.
pub fn math_site(shape: &MathShape) -> Synthesis {
    let source = CoreIR::app(
        shape.join.text(),
        vec![
            guard_term(&shape.subject, &shape.first),
            guard_term(&shape.subject, &shape.second),
        ],
    );
    let (Ok(first), Ok(second)) = (
        parse_exact(&shape.first.bound),
        parse_exact(&shape.second.bound),
    ) else {
        return math_refusal(
            source,
            shape.subject.clone(),
            "the guard bounds are not exact numbers",
        );
    };
    let first_implies = implies(shape.first.op, &first, shape.second.op, &second);
    let second_implies = implies(shape.second.op, &second, shape.first.op, &first);
    let (kept, removed, kept_bound, removed_bound) = match shape.join {
        // A conjunction keeps the stronger guard: the one that implies the other.
        GuardJoin::And => match (first_implies, second_implies) {
            (true, false) => (&shape.first, &shape.second, &first, &second),
            (false, true) => (&shape.second, &shape.first, &second, &first),
            (true, true) => (&shape.first, &shape.second, &first, &second),
            (false, false) => {
                return math_refusal(source, shape.subject.clone(), "neither guard is redundant");
            }
        },
        // A disjunction keeps the weaker guard: a disjunct that implies the
        // other is dead, so `A || B` is `B` when A implies B.
        GuardJoin::Or => match (first_implies, second_implies) {
            (true, false) => (&shape.second, &shape.first, &second, &first),
            (false, true) => (&shape.first, &shape.second, &first, &second),
            (true, true) => (&shape.first, &shape.second, &first, &second),
            (false, false) => {
                return math_refusal(
                    source,
                    shape.subject.clone(),
                    "neither disjunct is redundant",
                );
            }
        },
    };
    let kept_text = format!("{} {}", kept.op.text(), format_exact(kept_bound));
    let removed_text = format!("{} {}", removed.op.text(), format_exact(removed_bound));
    // The proof is canonical; the writer keeps the source spelling so a float
    // bound stays `1.0`, not the integer `1`.
    let kept_source = format!("{} {}", kept.op.text(), kept.bound);
    let removed_source = format!("{} {}", removed.op.text(), removed.bound);
    let reason = if shape.join == GuardJoin::And {
        format!("{} {kept_text} implies {removed_text} (and)", shape.subject)
    } else {
        format!("{} {removed_text} implies {kept_text} (or)", shape.subject)
    };
    let obligations = vec![
        Obligation {
            name: "same_subject",
            proved: true,
        },
        Obligation {
            name: "exact_bounds",
            proved: true,
        },
        Obligation {
            name: "pure_guard",
            proved: true,
        },
    ];
    let evidence = Evidence::Obligations {
        proved: obligations.len(),
        total: obligations.len(),
    };
    let witness = MathWitness {
        site: shape.subject.clone(),
        kept: kept_text,
        removed: removed_text,
        kept_source,
        removed_source,
        witness: reason,
    };
    Synthesis {
        proposal: Proposal {
            theory: Theory::Math,
            site: shape.subject.clone(),
            source,
            candidate: guard_term(&shape.subject, kept),
            measure: Measure {
                distinctions_before: 2,
                distinctions_after: 1,
                passes_before: 0,
                passes_after: 0,
                checks_before: 0,
                checks_after: 0,
            },
            cost: CostDelta::DeadGuardRemoved { count: 1 },
            obligations,
        },
        verdict: Verdict::Live(evidence),
        certificate: Some(Certificate::Math(witness)),
    }
}

/// The one gate a host- or adapter-applied rewrite passes: a `Live` verdict
/// and the certificate of the theory the site names. A live synthesis with no
/// certificate, or a certificate of another theory, is a named refusal.
pub fn apply_synthesis(synthesis: &Synthesis, theory: Theory) -> Result<&Certificate, String> {
    synthesis.certified(theory)
}

/// The reader-minted shape a site carries. The one driver matches the shape to
/// its theory; a caller never branches on a theory or a certificate type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    Table(CoreIR),
    EGraph {
        collection: String,
        key: String,
        guards: Guards,
    },
    Join(JoinShape, JoinGuards),
    Math(MathShape),
}

/// The one synthesis entry point: a site's shape selects the theory, and every
/// theory returns the same `Synthesis` with the one `Certificate` enum.
pub fn synthesize(shape: &Shape) -> Synthesis {
    match shape {
        Shape::Table(term) => table(term, Options::default()),
        Shape::EGraph {
            collection,
            key,
            guards,
        } => egraph_site(collection, key, *guards),
        Shape::Join(shape, guards) => join_site(shape, *guards),
        Shape::Math(shape) => math_site(shape),
    }
}

fn guard_term(subject: &str, guard: &Guard) -> CoreIR {
    CoreIR::app(
        "guard",
        vec![
            CoreIR::place(subject.to_string()),
            CoreIR::lit(guard.op.text()),
            CoreIR::lit(guard.bound.clone()),
        ],
    )
}

/// `strong` (the kept guard) implies `weak` (the removed one).
fn implies(strong: GuardOp, a: &rheo_math::Exact, weak: GuardOp, b: &rheo_math::Exact) -> bool {
    use GuardOp::{Ge, Gt, Le, Lt};
    match (strong, weak) {
        (Ge, Ge) => a >= b,
        (Ge, Gt) => a > b,
        (Gt, Ge) | (Gt, Gt) => a >= b,
        (Le, Le) | (Le, Lt) => a <= b,
        (Lt, Le) | (Lt, Lt) => a <= b,
        _ => false,
    }
}

/// Does a literal value satisfy one guard, exactly? `None` when either side is
/// not an exact number: a named constant has no value here, so the law refuses
/// rather than comparing a guess.
///
/// One knowledge law for both directions: the math theory asks whether one
/// guard implies another; a caller asks whether the value it passes satisfies
/// the callee's guard.
/// Does guard `a` imply guard `b` on one subject? Exact; `None` when either
/// bound is not a number. The knowledge law behind "the caller guarantees the
/// callee's precondition".
pub fn guard_implies(a: &Guard, b: &Guard) -> Option<bool> {
    let first = parse_exact(&a.bound).ok()?;
    let second = parse_exact(&b.bound).ok()?;
    Some(implies(a.op, &first, b.op, &second))
}

pub fn satisfies(value: &str, op: GuardOp, bound: &str) -> Option<bool> {
    use GuardOp::{Ge, Gt, Le, Lt};
    let value = parse_exact(value).ok()?;
    let bound = parse_exact(bound).ok()?;
    Some(match op {
        Ge => value >= bound,
        Gt => value > bound,
        Le => value <= bound,
        Lt => value < bound,
    })
}

fn math_refusal(source: CoreIR, site: String, why: &str) -> Synthesis {
    Synthesis {
        proposal: Proposal {
            theory: Theory::Math,
            site,
            candidate: source.clone(),
            source,
            measure: empty_measure(),
            cost: CostDelta::CanonicalNormalization,
            obligations: Vec::new(),
        },
        verdict: Verdict::Refused {
            phase: "math",
            why: why.to_string(),
        },
        certificate: None,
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
        assert!(
            certificate.receipt().contains("14 -> 8"),
            "{}",
            certificate.receipt()
        );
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
        assert!(
            certificate.receipt().contains("proof"),
            "{}",
            certificate.receipt()
        );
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
    fn the_join_theory_speaks_the_one_contract() {
        let shape = JoinShape {
            left: "holds".to_string(),
            right: "asserts".to_string(),
            left_key: "claim".to_string(),
            right_key: "asserted_claim".to_string(),
            residual: Some("!scopes.contains(&(argument.clone(), scope.clone()))".to_string()),
            body: JoinBody::Count,
            projection: None,
        };
        let guards = JoinGuards {
            independent_inner: true,
            pure_keys: true,
            total_key_eq: true,
            no_aliasing_mutation: true,
            no_control_escape: true,
            order_preserving_probe: true,
        };
        let synthesis = join_site(&shape, guards);
        assert!(synthesis.live(), "{}", synthesis.receipt());
        assert_eq!(synthesis.proposal.theory, Theory::Join);
        assert_eq!(synthesis.proposal.measure.distinctions_before, 2);
        assert_eq!(synthesis.proposal.measure.distinctions_after, 1);
        assert_eq!(synthesis.proposal.obligations.len(), 6);
        assert!(synthesis.proposal.obligations.iter().all(|o| o.proved));
        match &synthesis.proposal.cost {
            CostDelta::Asymptotic { before, after } => {
                assert_eq!(before.comparisons, crate::refine::Cost::Quad);
                assert_eq!(after.comparisons, crate::refine::Cost::Linear);
                assert_eq!(after.extra_space, crate::refine::Cost::Linear);
            }
            other => panic!("expected an asymptotic cost, got {other:?}"),
        }
        let certificate = synthesis.certificate.expect("certificate");
        assert!(matches!(certificate, Certificate::Join(_)));
        assert_eq!(certificate.theory(), Theory::Join);
        assert!(
            certificate.receipt().contains("count"),
            "{}",
            certificate.receipt()
        );
        assert!(
            certificate.receipt().contains("scopes.contains"),
            "{}",
            certificate.receipt()
        );
    }

    #[test]
    fn a_first_match_lookup_is_certified() {
        let shape = JoinShape {
            left: "relations".to_string(),
            right: "accepted".to_string(),
            left_key: "relation".to_string(),
            right_key: "row.relation".to_string(),
            residual: None,
            body: JoinBody::First,
            projection: None,
        };
        let synthesis = join_site(
            &shape,
            JoinGuards {
                independent_inner: true,
                pure_keys: true,
                total_key_eq: true,
                no_aliasing_mutation: true,
                no_control_escape: true,
                order_preserving_probe: true,
            },
        );
        assert!(synthesis.live(), "{}", synthesis.receipt());
        let certificate = synthesis.certificate.expect("certificate");
        assert!(matches!(certificate, Certificate::Join(_)));
        assert!(
            certificate.receipt().contains("body first"),
            "{}",
            certificate.receipt()
        );
    }

    #[test]
    fn a_push_join_is_certified() {
        let shape = JoinShape {
            left: "xs".to_string(),
            right: "ys".to_string(),
            left_key: "xk".to_string(),
            right_key: "yk".to_string(),
            residual: None,
            body: JoinBody::Push,
            projection: Some("(xk, yv)".to_string()),
        };
        let synthesis = join_site(
            &shape,
            JoinGuards {
                independent_inner: true,
                pure_keys: true,
                total_key_eq: true,
                no_aliasing_mutation: true,
                no_control_escape: true,
                order_preserving_probe: true,
            },
        );
        assert!(synthesis.live(), "{}", synthesis.receipt());
        assert!(matches!(synthesis.verdict, Verdict::Live(_)));
        let certificate = synthesis.certificate.as_ref().expect("certificate");
        assert!(
            certificate.receipt().contains("body push"),
            "{}",
            certificate.receipt()
        );
        assert!(synthesis.receipt().contains("Quad -> Linear"));
    }

    #[test]
    fn a_failed_join_obligation_refuses() {
        let shape = JoinShape {
            left: "holds".to_string(),
            right: "asserts".to_string(),
            left_key: "claim".to_string(),
            right_key: "asserted_claim".to_string(),
            residual: Some("!scopes.contains(&(argument.clone(), scope.clone()))".to_string()),
            body: JoinBody::Count,
            projection: None,
        };
        let synthesis = join_site(
            &shape,
            JoinGuards {
                independent_inner: true,
                pure_keys: true,
                total_key_eq: true,
                no_aliasing_mutation: false,
                no_control_escape: true,
                order_preserving_probe: true,
            },
        );
        assert!(!synthesis.live());
        assert!(matches!(
            synthesis.verdict,
            Verdict::Refused { phase: "join", .. }
        ));
        assert!(synthesis.certificate.is_none());
        assert!(
            synthesis
                .proposal
                .obligations
                .iter()
                .any(|o| o.name == "no_aliasing_mutation" && !o.proved)
        );
    }

    #[test]
    fn the_math_theory_drops_a_redundant_guard_exactly() {
        let shape = MathShape {
            subject: "energy".to_string(),
            first: Guard {
                op: GuardOp::Ge,
                bound: "1.8".to_string(),
            },
            second: Guard {
                op: GuardOp::Ge,
                bound: "1.75".to_string(),
            },
            join: GuardJoin::And,
        };
        let synthesis = math_site(&shape);
        assert!(synthesis.live(), "{}", synthesis.receipt());
        assert_eq!(synthesis.proposal.theory, Theory::Math);
        assert_eq!(synthesis.proposal.measure.distinctions_before, 2);
        assert_eq!(synthesis.proposal.measure.distinctions_after, 1);
        assert_eq!(
            synthesis.proposal.cost,
            CostDelta::DeadGuardRemoved { count: 1 }
        );
        let certificate = synthesis.certificate.expect("certificate");
        match certificate {
            Certificate::Math(witness) => {
                assert_eq!(witness.kept, ">= 1.8");
                assert_eq!(witness.removed, ">= 1.75");
                assert!(witness.witness.contains("1.8"), "{witness:?}");
            }
            other => panic!("expected a math witness, got {other:?}"),
        }
    }

    #[test]
    fn the_stronger_lower_bound_is_kept() {
        let shape = MathShape {
            subject: "energy".to_string(),
            first: Guard {
                op: GuardOp::Ge,
                bound: "2".to_string(),
            },
            second: Guard {
                op: GuardOp::Ge,
                bound: "3".to_string(),
            },
            join: GuardJoin::And,
        };
        let synthesis = math_site(&shape);
        let Certificate::Math(witness) = synthesis.certificate.expect("certificate") else {
            panic!("expected a math witness");
        };
        assert_eq!(witness.kept, ">= 3");
        assert_eq!(witness.removed, ">= 2");
    }

    #[test]
    fn a_weaker_disjunct_is_kept() {
        // `distance <= 1.0 || distance < 1.0e-6`: the second disjunct implies
        // the first, so the disjunction is `distance <= 1.0`.
        let shape = MathShape {
            subject: "distance".to_string(),
            first: Guard {
                op: GuardOp::Le,
                bound: "1.0".to_string(),
            },
            second: Guard {
                op: GuardOp::Lt,
                bound: "1.0e-6".to_string(),
            },
            join: GuardJoin::Or,
        };
        let synthesis = math_site(&shape);
        assert!(synthesis.live(), "{}", synthesis.receipt());
        let Certificate::Math(witness) = synthesis.certificate.expect("certificate") else {
            panic!("expected a math witness");
        };
        assert_eq!(witness.kept, "<= 1");
        assert_eq!(witness.kept_source, "<= 1.0");
        assert_eq!(witness.removed, "< 0.000001");
        assert_eq!(witness.removed_source, "< 1.0e-6");
        assert!(witness.witness.contains("(or)"), "{witness:?}");
    }

    #[test]
    fn an_or_pair_with_no_implication_refuses() {
        let shape = MathShape {
            subject: "x".to_string(),
            first: Guard {
                op: GuardOp::Ge,
                bound: "1".to_string(),
            },
            second: Guard {
                op: GuardOp::Le,
                bound: "2".to_string(),
            },
            join: GuardJoin::Or,
        };
        let synthesis = math_site(&shape);
        assert!(!synthesis.live());
        assert!(matches!(
            synthesis.verdict,
            Verdict::Refused { phase: "math", .. }
        ));
    }

    #[test]
    fn a_non_implying_guard_pair_refuses() {
        let shape = MathShape {
            subject: "energy".to_string(),
            first: Guard {
                op: GuardOp::Ge,
                bound: "1.8".to_string(),
            },
            second: Guard {
                op: GuardOp::Le,
                bound: "2.0".to_string(),
            },
            join: GuardJoin::And,
        };
        let synthesis = math_site(&shape);
        assert!(!synthesis.live());
        assert!(matches!(
            synthesis.verdict,
            Verdict::Refused { phase: "math", .. }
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
    #[test]
    fn the_driver_dispatches_each_theory_with_its_certificate() {
        let table = synthesize(&Shape::Table(CoreIR::branch(
            CoreIR::var("heavy"),
            CoreIR::lit("IRON"),
            CoreIR::branch(
                CoreIR::var("clothed"),
                CoreIR::lit("SKIN"),
                CoreIR::lit("SKIN"),
            ),
        )));
        assert!(table.live(), "{}", table.receipt());
        assert!(matches!(table.certificate, Some(Certificate::Table(_))));
        assert!(
            table.proposal.site.contains("heavy"),
            "{}",
            table.proposal.site
        );
        assert!(apply_synthesis(&table, Theory::Table).is_ok());

        let egraph = synthesize(&Shape::EGraph {
            collection: "candidates".to_string(),
            key: "|x| *x".to_string(),
            guards: guards(),
        });
        assert!(egraph.live(), "{}", egraph.receipt());
        assert!(matches!(egraph.certificate, Some(Certificate::EGraph(_))));
        assert_eq!(egraph.proposal.site, "candidates sort_by |x| *x");

        let join = synthesize(&Shape::Join(
            JoinShape {
                left: "relations".to_string(),
                right: "accepted".to_string(),
                left_key: "relation".to_string(),
                right_key: "row.relation".to_string(),
                residual: None,
                body: JoinBody::First,
                projection: None,
            },
            JoinGuards {
                independent_inner: true,
                pure_keys: true,
                total_key_eq: true,
                no_aliasing_mutation: true,
                no_control_escape: true,
                order_preserving_probe: true,
            },
        ));
        assert!(join.live(), "{}", join.receipt());
        assert!(matches!(join.certificate, Some(Certificate::Join(_))));
        assert_eq!(join.proposal.site, "relations join accepted");

        let math = synthesize(&Shape::Math(MathShape {
            subject: "distance".to_string(),
            first: Guard {
                op: GuardOp::Le,
                bound: "1.0".to_string(),
            },
            second: Guard {
                op: GuardOp::Lt,
                bound: "1.0e-6".to_string(),
            },
            join: GuardJoin::Or,
        }));
        assert!(math.live(), "{}", math.receipt());
        assert!(matches!(math.certificate, Some(Certificate::Math(_))));
        assert_eq!(math.proposal.site, "distance");
    }
    #[test]
    fn a_rewrite_cannot_fire_without_its_certificate() {
        let live = table(
            &CoreIR::branch(
                CoreIR::var("heavy"),
                CoreIR::lit("IRON"),
                CoreIR::branch(
                    CoreIR::var("clothed"),
                    CoreIR::lit("SKIN"),
                    CoreIR::lit("SKIN"),
                ),
            ),
            Options::default(),
        );
        assert!(apply_synthesis(&live, Theory::Table).is_ok());
        assert!(
            apply_synthesis(&live, Theory::Math).is_err(),
            "a table certificate is not a math certificate"
        );

        let mut missing = live.clone();
        missing.certificate = None;
        let error = apply_synthesis(&missing, Theory::Table)
            .expect_err("a live synthesis with no certificate");
        assert!(error.contains("no certificate"), "{error}");

        let mut refused = live.clone();
        refused.verdict = Verdict::Refused {
            phase: "test",
            why: "the driver refused".to_string(),
        };
        assert!(apply_synthesis(&refused, Theory::Table).is_err());
    }
}

#[cfg(test)]
mod guard_satisfies_tests {
    use super::*;

    #[test]
    fn a_value_satisfies_a_guard_exactly() {
        // The fracture shape: the body guards `energy > 1.75`, the doc says
        // `1.8`; a caller at 1.79 satisfies the body's guard and not the doc's.
        assert_eq!(satisfies("1.79", GuardOp::Gt, "1.75"), Some(true));
        assert_eq!(satisfies("1.79", GuardOp::Ge, "1.8"), Some(false));
        // The boundary is exact, not approximate.
        assert_eq!(satisfies("1", GuardOp::Le, "1"), Some(true));
        assert_eq!(satisfies("1", GuardOp::Lt, "1"), Some(false));
        // A decimal literal is an exact rational, so it compares exactly.
        assert_eq!(satisfies("1.0/3.0", GuardOp::Lt, "1"), Some(true));
        // A named bound is not a number: the law refuses rather than guesses.
        assert_eq!(satisfies("1", GuardOp::Lt, "MAX_SIDE"), None);
    }
}

#[cfg(test)]
mod guard_implies_tests {
    use super::*;

    fn guard(op: GuardOp, bound: &str) -> Guard {
        Guard {
            op,
            bound: bound.to_string(),
        }
    }

    #[test]
    fn a_caller_guard_implies_a_callee_guard_exactly() {
        // `energy >= 1.8` guarantees `energy > 1.75`; it does not guarantee
        // `energy > 1.81`, and a named bound is not comparable.
        assert_eq!(
            guard_implies(&guard(GuardOp::Ge, "1.8"), &guard(GuardOp::Gt, "1.75")),
            Some(true)
        );
        assert_eq!(
            guard_implies(&guard(GuardOp::Ge, "1.8"), &guard(GuardOp::Gt, "1.81")),
            Some(false)
        );
        assert_eq!(
            guard_implies(&guard(GuardOp::Ge, "LIMIT"), &guard(GuardOp::Gt, "1.75")),
            None
        );
    }
}
