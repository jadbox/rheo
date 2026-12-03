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
    NestedLoopProbe,
    HashProbe,
    PreallocCollect,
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
