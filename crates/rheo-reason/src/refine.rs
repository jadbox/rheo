//! The refinement certificate: one ledger row for an algorithm move.
//!
//! `CanonicalOp` is `Body::key()` (a spelling-erased projection), `RealizationForm`
//! is how the operation is computed, and `ResourceProfile` is a componentwise
//! partial order over a small cost ladder. No new IR: the profile is derived
//! from the realization, and the receipt can recompute it.

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Cost {
    Zero,
    Const,
    Log,
    Linear,
    NLogN,
    Quad,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

/// The first certificate: a stable `sort_by_key` + `first` is one linear scan.
pub fn sort_first_certificate(collection: &str, key: &str) -> Refinement {
    Refinement {
        op: format!("min_by_key({collection}, {key})"),
        from: RealizationForm::SortThenFirst,
        to: RealizationForm::SingleScanMin,
        before: profile(RealizationForm::SortThenFirst),
        after: profile(RealizationForm::SingleScanMin),
        obligations: vec![
            ("stable_sort", Obligation::Proved),
            ("pure_key", Obligation::Proved),
            ("one_later_use", Obligation::Proved),
            ("order_unobserved", Obligation::Proved),
        ],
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
pub fn argmin_certificate(collection: &str, key: &str, facts: ArgMinFacts) -> Refinement {
    Refinement {
        op: format!("argmin({collection}, {key})"),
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

    #[test]
    fn a_sort_then_first_dominates_a_one_scan() {
        let certificate = sort_first_certificate("events", "|event| event.page");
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
    fn an_argmin_is_an_equal_profile_normalization() {
        let facts = ArgMinFacts {
            domain_below_pos_inf: true,
            first_tie: true,
            single_key_eval: true,
            no_capture: true,
            sentinel_dead: true,
        };
        let certificate = argmin_certificate("times", "(sample - time).abs()", facts);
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
            !argmin_certificate("times", "k", missed).accepted_normalization(),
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
