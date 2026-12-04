//! The refinement certificate: one ledger row for an algorithm move.
//!
//! `CanonicalOp` is `Body::key()` (a spelling-erased projection), `RealizationForm`
//! is how the operation is computed, and `ResourceProfile` is a componentwise
//! partial order over a small cost ladder. No new IR: the profile is derived
//! from the realization, and the receipt can recompute it.

use crate::synth_body::{ArgTarget, Body, KeyDomain, KeyOrder, NoWinner, Tie, Transform};

/// One canonical ArgMin body: the key is compared, never returned, and the
/// empty guard/tail stay outside. It is the same object the prose path builds.
fn argmin_body(
    collection: &str,
    param: &str,
    key: &str,
    target: ArgTarget,
    order: KeyOrder,
    no_winner: NoWinner,
) -> Body {
    Body::ArgMin {
        transform: Transform {
            collection: collection.to_string(),
            filter: None,
            map: None,
            map_ref: false,
            fallible: false,
            copied: false,
            cloned: false,
            prefix: Vec::new(),
            binders: None,
        },
        key: (param.to_string(), key.to_string()),
        target,
        tie: Tie::First,
        order,
        no_winner,
    }
}

/// The closure's `(param, body)`: `|event| event.page` -> (`event`,
/// `event.page`). A key that is not a closure keeps the empty param.
fn closure_parts(key: &str) -> (&str, &str) {
    let key = key.trim();
    if let Some(rest) = key.strip_prefix('|')
        && let Some((param, expression)) = rest.split_once('|')
    {
        return (param.trim(), expression.trim());
    }
    ("", key)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Cost {
    Zero,
    Const,
    Log,
    Linear,
    NLogN,
    Quad,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct ResourceProfile {
    /// Full traversals of the collection by the law's steps.
    pub passes: Cost,
    /// Key/equality comparisons as a function of n.
    pub comparisons: Cost,
    /// Allocation events (0, 1, …).
    pub allocs: Cost,
    /// Worst-case auxiliary space.
    pub extra_space: Cost,
}

impl ResourceProfile {
    /// `Some(true)` iff every axis is no worse and at least one is strictly
    /// better; `Some(false)` if any axis is worse; `None` if the axes trade.
    pub fn dominates(&self, before: &Self) -> Option<bool> {
        let axes = [
            (self.passes, before.passes),
            (self.comparisons, before.comparisons),
            (self.allocs, before.allocs),
            (self.extra_space, before.extra_space),
        ];
        if axes.iter().any(|(after, before)| after > before) {
            return Some(false);
        }
        if axes.iter().any(|(after, before)| after < before) {
            Some(true)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RealizationForm {
    ImperativeLoop,
    IteratorChain,
    TwoPass,
    FusedOnePass,
    SortThenFirst,
    SingleScanMin,
    ImperativeArgMin,
    SingleScanArgMin,
    NestedLoopProbe,
    HashProbe,
    PreallocCollect,
}

impl RealizationForm {
    /// A well-founded orientation for an A4 normalization: a move is admitted
    /// only **toward** the canonical form. Without it the predicate is
    /// symmetric (`loop -> chain` and `chain -> loop` both "no worse"), so a
    /// normalizer could cycle forever (C4.5).
    pub fn canonical_rank(self) -> u8 {
        match self {
            RealizationForm::ImperativeLoop
            | RealizationForm::ImperativeArgMin
            | RealizationForm::NestedLoopProbe
            | RealizationForm::SortThenFirst => 0,
            RealizationForm::TwoPass => 1,
            RealizationForm::IteratorChain
            | RealizationForm::FusedOnePass
            | RealizationForm::SingleScanMin
            | RealizationForm::SingleScanArgMin
            | RealizationForm::PreallocCollect => 2,
            RealizationForm::HashProbe => 3,
        }
    }
}

/// The profile is **derived** from the form; it is not a field on `Body`/`Spec`.
pub fn profile(form: RealizationForm) -> ResourceProfile {
    match form {
        RealizationForm::SortThenFirst => ResourceProfile {
            passes: Cost::Const,
            comparisons: Cost::NLogN,
            allocs: Cost::Const,
            extra_space: Cost::Linear,
        },
        RealizationForm::SingleScanMin => ResourceProfile {
            passes: Cost::Const,
            comparisons: Cost::Linear,
            allocs: Cost::Zero,
            extra_space: Cost::Const,
        },
        RealizationForm::ImperativeArgMin | RealizationForm::SingleScanArgMin => ResourceProfile {
            passes: Cost::Const,
            comparisons: Cost::Linear,
            allocs: Cost::Zero,
            extra_space: Cost::Const,
        },
        RealizationForm::TwoPass => ResourceProfile {
            passes: Cost::Const,
            comparisons: Cost::Linear,
            allocs: Cost::Zero,
            extra_space: Cost::Const,
        },
        RealizationForm::FusedOnePass => ResourceProfile {
            passes: Cost::Const,
            comparisons: Cost::Linear,
            allocs: Cost::Zero,
            extra_space: Cost::Const,
        },
        _ => ResourceProfile {
            passes: Cost::Const,
            comparisons: Cost::Linear,
            allocs: Cost::Zero,
            extra_space: Cost::Const,
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Obligation {
    Proved,
    Refused(&'static str),
}

#[derive(Clone, Debug)]
pub struct Refinement {
    /// The spelling-erased operation (`Body::key()` when a body is available;
    /// the text law's canonical `min_by_key(collection, key)` here).
    pub op: String,
    pub from: RealizationForm,
    pub to: RealizationForm,
    pub before: ResourceProfile,
    pub after: ResourceProfile,
    pub obligations: Vec<(&'static str, Obligation)>,
}

impl Refinement {
    /// An **A4 normalization**: every obligation proved, the after profile no
    /// worse on every axis, and the move oriented **toward** the canonical
    /// form. An equal profile is admitted only in that direction; the reverse
    /// is refused, so the normalizer terminates. A5's strict Pareto is
    /// `accepted`.
    pub fn accepted_normalization(&self) -> bool {
        let axes = [
            (self.after.passes, self.before.passes),
            (self.after.comparisons, self.before.comparisons),
            (self.after.allocs, self.before.allocs),
            (self.after.extra_space, self.before.extra_space),
        ];
        self.to.canonical_rank() > self.from.canonical_rank()
            && axes.iter().all(|(after, before)| after <= before)
            && self
                .obligations
                .iter()
                .all(|(_, obligation)| *obligation == Obligation::Proved)
    }

    /// A move is accepted when every obligation is proved and the after
    /// profile strictly Pareto-dominates the before profile.
    pub fn accepted(&self) -> bool {
        self.after.dominates(&self.before) == Some(true)
            && self
                .obligations
                .iter()
                .all(|(_, obligation)| *obligation == Obligation::Proved)
    }
}

/// The facts the stable-sort + first law observed at its site. None is
/// hardcoded: a caller that cannot prove one passes `false`, and the
/// certificate refuses the move by name.
#[derive(Clone, Copy, Debug)]
pub struct SortFacts {
    /// The source sorts with `sort_by_key`/`sort_by` (stable), not an
    /// `unstable` variant.
    pub stable_sort: bool,
    /// The key is a pure path/field expression, not a call or a side effect.
    pub pure_key: bool,
    /// The sorted sequence is read once after the sort: the `first()` chain.
    pub one_later_use: bool,
    /// No later operation observes the sort's order (`take`, `last`, ...).
    pub order_unobserved: bool,
}

/// The first certificate: a stable `sort_by_key` + `first` is one linear scan.
pub fn sort_first_certificate(collection: &str, key: &str, facts: SortFacts) -> Refinement {
    let (param, expression) = closure_parts(key);
    let body = argmin_body(
        collection,
        param,
        expression,
        ArgTarget::Element,
        KeyOrder::Total,
        NoWinner::Partial,
    );
    Refinement {
        op: body.key(),
        from: RealizationForm::SortThenFirst,
        to: RealizationForm::SingleScanMin,
        before: profile(RealizationForm::SortThenFirst),
        after: profile(RealizationForm::SingleScanMin),
        obligations: {
            let row = |name: &'static str, proved: bool| {
                (
                    name,
                    if proved {
                        Obligation::Proved
                    } else {
                        Obligation::Refused(name)
                    },
                )
            };
            vec![
                row("stable_sort", facts.stable_sort),
                row("pure_key", facts.pure_key),
                row("one_later_use", facts.one_later_use),
                row("order_unobserved", facts.order_unobserved),
            ]
        },
    }
}

/// The facts the argmin law actually checked. The certificate records each as
/// `Proved` or `Refused`; none is hardcoded.
#[derive(Clone, Copy, Debug)]
pub struct ArgMinFacts {
    /// The emitted filter is exactly the loop's domain: `d < +INFINITY`.
    pub domain_below_pos_inf: bool,
    /// `min_by` keeps the first minimum, matching the source's strict `<`.
    pub first_tie: bool,
    /// The key is mapped once per element, as the source evaluates `d` once.
    pub single_key_eval: bool,
    /// The map binds the source's own index/sample, so the key is not captured.
    pub no_capture: bool,
    /// `distance` is unread and `best` is unwritten after the loop.
    pub sentinel_dead: bool,
}

impl ArgMinFacts {
    fn obligations(self) -> Vec<(&'static str, Obligation)> {
        let row = |name, proved: bool| {
            (
                name,
                if proved {
                    Obligation::Proved
                } else {
                    Obligation::Refused(name)
                },
            )
        };
        vec![
            row("domain_below_pos_inf", self.domain_below_pos_inf),
            row("first_tie", self.first_tie),
            row("single_key_eval", self.single_key_eval),
            row("no_capture", self.no_capture),
            row("sentinel_dead", self.sentinel_dead),
        ]
    }
}

/// The argmin loop is a single scan; the loop and `min_by` have equal
/// profiles. It is an A4 normalization, not a strict Pareto refinement.
pub fn argmin_certificate(
    collection: &str,
    param: &str,
    key: &str,
    facts: ArgMinFacts,
) -> Refinement {
    let body = argmin_body(
        collection,
        param,
        key,
        ArgTarget::Index,
        KeyOrder::Partial(KeyDomain::BelowPosInf),
        NoWinner::FirstIndex,
    );
    Refinement {
        op: body.key(),
        from: RealizationForm::ImperativeArgMin,
        to: RealizationForm::SingleScanArgMin,
        before: profile(RealizationForm::ImperativeArgMin),
        after: profile(RealizationForm::SingleScanArgMin),
        obligations: facts.obligations(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proved() -> SortFacts {
        SortFacts {
            stable_sort: true,
            pure_key: true,
            one_later_use: true,
            order_unobserved: true,
        }
    }

    #[test]
    fn a_sort_then_first_dominates_a_one_scan() {
        let certificate = sort_first_certificate("events", "|event| event.page", proved());
        assert!(certificate.accepted(), "{certificate:?}");
        assert_eq!(
            certificate.before.comparisons,
            Cost::NLogN,
            "{certificate:?}"
        );
        assert_eq!(certificate.after.comparisons, Cost::Linear);
        assert_eq!(certificate.before.extra_space, Cost::Linear);
        assert_eq!(certificate.after.extra_space, Cost::Const);
    }

    #[test]
    fn a_refused_sort_fact_refuses_the_move() {
        let facts = proved();
        for missed in [
            SortFacts {
                stable_sort: false,
                ..facts
            },
            SortFacts {
                pure_key: false,
                ..facts
            },
            SortFacts {
                one_later_use: false,
                ..facts
            },
            SortFacts {
                order_unobserved: false,
                ..facts
            },
        ] {
            let certificate = sort_first_certificate("events", "|event| event.page", missed);
            assert!(!certificate.accepted(), "{missed:?}");
            assert!(
                certificate
                    .obligations
                    .iter()
                    .any(|(_, obligation)| matches!(obligation, Obligation::Refused(_))),
                "{missed:?}"
            );
        }
    }

    #[test]
    fn an_argmin_is_an_equal_profile_normalization() {
        let facts = ArgMinFacts {
            domain_below_pos_inf: true,
            first_tie: true,
            single_key_eval: true,
            no_capture: true,
            sentinel_dead: true,
        };
        let certificate = argmin_certificate("times", "sample", "(sample - time).abs()", facts);
        assert!(
            !certificate.accepted(),
            "equal profile is not a strict Pareto"
        );
        assert!(certificate.accepted_normalization(), "{certificate:?}");
        // A refused fact is not a normalization.
        let missed = ArgMinFacts {
            sentinel_dead: false,
            ..facts
        };
        assert!(
            !argmin_certificate("times", "sample", "k", missed).accepted_normalization(),
            "an unproved obligation must refuse"
        );
        // The reverse direction is refused: an A4 move is oriented.
        let mut reverse = certificate.clone();
        std::mem::swap(&mut reverse.from, &mut reverse.to);
        reverse.before = certificate.after;
        reverse.after = certificate.before;
        assert!(
            !reverse.accepted_normalization(),
            "a normalization must not run backward"
        );
    }

    #[test]
    fn a_certificate_names_the_canonical_body() {
        let sort = sort_first_certificate("events", "|event| event.page", proved());
        assert!(sort.op.contains("argmin"), "{}", sort.op);
        assert!(sort.op.contains("\"Element\""), "{}", sort.op);
        assert!(sort.op.contains("\"Total\""), "{}", sort.op);
        let facts = ArgMinFacts {
            domain_below_pos_inf: true,
            first_tie: true,
            single_key_eval: true,
            no_capture: true,
            sentinel_dead: true,
        };
        let arg = argmin_certificate("times", "sample", "(sample - time).abs()", facts);
        assert!(arg.op.contains("\"Index\""), "{}", arg.op);
        assert!(arg.op.contains("BelowPosInf"), "{}", arg.op);
        assert!(arg.op.contains("\"FirstIndex\""), "{}", arg.op);
    }

    #[test]
    fn an_equal_or_worse_profile_is_not_a_refinement() {
        let equal = ResourceProfile {
            passes: Cost::Const,
            comparisons: Cost::Linear,
            allocs: Cost::Zero,
            extra_space: Cost::Const,
        };
        assert_eq!(equal.dominates(&equal), None);
        let worse = ResourceProfile {
            passes: Cost::Const,
            comparisons: Cost::Quad,
            allocs: Cost::Const,
            extra_space: Cost::Linear,
        };
        assert_eq!(worse.dominates(&equal), Some(false));
    }
}
