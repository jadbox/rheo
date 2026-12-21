//! One obligation vocabulary for both projections.
//!
//! A rewrite and a redaction are the same shape: a law removes something, and
//! it may do so only when every obligation it depends on is discharged. Code
//! states its obligations in `cegis::{Proposal, Obligation}` and the guard
//! structs (`egraph::Guards`, `FusionGuards`, `JoinGuards`); prose states them
//! per cut law here. The registry is the one place a name is defined, so a law
//! cannot invent an obligation the other projection never measured.
//!
//! The registry is also the falsifier: a law name that resolves to nothing, or
//! an obligation no projection discharges, fails the gate.

/// Which projection can discharge an obligation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection {
    Code,
    Prose,
}

/// One named condition a law depends on. A failed obligation is a refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Obligation {
    pub name: &'static str,
    pub projection: Projection,
    pub meaning: &'static str,
}

const fn code(name: &'static str, meaning: &'static str) -> Obligation {
    Obligation {
        name,
        projection: Projection::Code,
        meaning,
    }
}

const fn prose(name: &'static str, meaning: &'static str) -> Obligation {
    Obligation {
        name,
        projection: Projection::Prose,
        meaning,
    }
}

/// Every obligation either projection may cite.
pub const OBLIGATIONS: &[Obligation] = &[
    // Code: the sort-then-first law.
    code("stable_sort", "the sort is stable"),
    code("pure_key", "the sort key has no side effect"),
    code("order_unobserved", "no later use observes the sorted order"),
    code(
        "pure_source",
        "the mapped source is pure, so a no-op map copies nothing",
    ),
    // Code: the fusion law.
    code("same_source", "both folds consume one collection"),
    code("pure_steps", "both fold steps are pure"),
    code("no_mutation", "neither fold mutates the collection"),
    code("order_preserved", "each accumulator sees the source order"),
    // Code: the join law.
    code(
        "independent_inner",
        "the inner loop is not correlated with the outer",
    ),
    code("pure_keys", "both join keys are pure"),
    code("total_key_eq", "the equality key is total over both sides"),
    code(
        "no_aliasing_mutation",
        "the index is not aliased by a later write",
    ),
    code("no_control_escape", "no body arm escapes the loop"),
    code(
        "order_preserving_probe",
        "the probe keeps the nested-loop output order",
    ),
    // Code: the math law.
    code("exact_bounds", "a guard bound is an exact rational"),
    code("same_subject", "both guards constrain one subject"),
    // Prose: the layout cut.
    prose("no_admitted_claim", "the span admits no claim"),
    prose("no_event", "the span attests no event"),
    prose("no_number", "the span carries no numbered quantity"),
    prose(
        "boundary_retained",
        "a table, heading, or candidate neighbour is kept",
    ),
    prose(
        "rebuilt_ledger_sound",
        "the rebuilt claim/event/number ledger equals the source",
    ),
    // Prose: the class cuts.
    prose("carries_no_claim", "a scaffolding span asserts nothing"),
    prose(
        "same_claim",
        "a duplicate states one already-retained claim",
    ),
    prose(
        "premises_retained",
        "every premise of an entailed conclusion is kept",
    ),
    prose(
        "unique_conclusion",
        "the sentence carries the entailed claim and no other",
    ),
    prose("udr_zero", "no non-entailed claim is dropped"),
];

/// Is a law's stated obligation a declared one?
/// Returns `true` when `OBLIGATIONS` contains an entry whose name is `name`.
pub fn is_declared(name: &str) -> bool {
    OBLIGATIONS.iter().any(|obligation| obligation.name == name)
}

/// The obligations one projection may discharge.
pub fn for_projection(projection: Projection) -> impl Iterator<Item = &'static Obligation> {
    OBLIGATIONS
        .iter()
        .filter(move |obligation| obligation.projection == projection)
}

/// The cut laws prose may cite. A law names the obligations the compaction
/// verifier actually discharged for that class of removed span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutLaw {
    LayoutCode,
    LayoutFurniture,
    LayoutNonClaim,
    LayoutOther,
    Scaffolding,
    Duplicate,
    Entailed,
}

impl CutLaw {
    pub const ALL: &'static [CutLaw] = &[
        Self::LayoutCode,
        Self::LayoutFurniture,
        Self::LayoutNonClaim,
        Self::LayoutOther,
        Self::Scaffolding,
        Self::Duplicate,
        Self::Entailed,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::LayoutCode => "layout-code",
            Self::LayoutFurniture => "layout-furniture",
            Self::LayoutNonClaim => "layout-nonclaim",
            Self::LayoutOther => "layout-other",
            Self::Scaffolding => "scaffolding",
            Self::Duplicate => "duplicate",
            Self::Entailed => "entailed",
        }
    }

    /// What the verifier discharged, not what the law hopes for.
    pub fn obligations(self) -> &'static [&'static str] {
        const LAYOUT: &[&str] = &[
            "no_admitted_claim",
            "no_event",
            "no_number",
            "boundary_retained",
            "rebuilt_ledger_sound",
        ];
        match self {
            Self::LayoutCode | Self::LayoutFurniture | Self::LayoutNonClaim | Self::LayoutOther => {
                LAYOUT
            }
            Self::Scaffolding => &["carries_no_claim", "rebuilt_ledger_sound"],
            Self::Duplicate => &["same_claim", "rebuilt_ledger_sound"],
            Self::Entailed => &[
                "premises_retained",
                "unique_conclusion",
                "udr_zero",
                "rebuilt_ledger_sound",
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cut_law_cites_declared_obligations() {
        for law in CutLaw::ALL {
            assert!(!law.obligations().is_empty(), "{} cites none", law.name());
            for obligation in law.obligations() {
                assert!(is_declared(obligation), "{} is not declared", obligation);
            }
        }
    }

    #[test]
    fn obligation_names_are_unique_and_nonempty() {
        for (index, obligation) in OBLIGATIONS.iter().enumerate() {
            assert!(!obligation.name.is_empty());
            assert!(!obligation.meaning.is_empty());
            assert!(
                OBLIGATIONS[index + 1..]
                    .iter()
                    .all(|other| other.name != obligation.name),
                "duplicate {}",
                obligation.name
            );
        }
    }

    #[test]
    fn the_code_guards_are_all_registered() {
        // The names the code theories discharge, one vocabulary with prose.
        let guards = [
            "stable_sort",
            "pure_key",
            "order_unobserved",
            "pure_source",
            "same_source",
            "pure_steps",
            "no_mutation",
            "order_preserved",
            "independent_inner",
            "pure_keys",
            "total_key_eq",
            "no_aliasing_mutation",
            "no_control_escape",
            "order_preserving_probe",
            "exact_bounds",
            "same_subject",
        ];
        for name in guards {
            assert!(is_declared(name), "{name} is not registered");
        }
    }

    #[test]
    fn both_projections_are_nonempty() {
        assert!(for_projection(Projection::Code).count() >= 16);
        assert!(for_projection(Projection::Prose).count() >= 10);
    }
}
