//! One canonical tier vocabulary shared across crates.
//!
//! A tier names the epistemic or provenance status of an attested item. Crate
//! enums keep their own membership and ranking; their labels and label parsing
//! go through this table so wire spellings cannot drift.

/// Canonical tier across reasoner, response, reader, form, and host surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tier {
    /// Stated in the source.
    Observed,
    /// Derived by a rule.
    Inferred,
    /// Declared by the user or a shared domain.
    Declared,
    /// No answer; the missing link is named elsewhere.
    Unknown,
    /// A forecast about the actual world.
    Predicted,
    /// A branch assumption.
    Hypothesized,
    /// A consequence derived under a hypothesis.
    Hypothetical,
    /// A searched page range where no witness was found.
    Coverage,
    /// A built-in form or vocabulary entry.
    Builtin,
}

impl Tier {
    /// Every canonical tier, in table order.
    pub const ALL: [Self; 9] = [
        Self::Observed,
        Self::Inferred,
        Self::Declared,
        Self::Unknown,
        Self::Predicted,
        Self::Hypothesized,
        Self::Hypothetical,
        Self::Coverage,
        Self::Builtin,
    ];

    /// Canonical lowercase wire label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Observed => "observed",
            Self::Inferred => "inferred",
            Self::Declared => "declared",
            Self::Unknown => "unknown",
            Self::Predicted => "predicted",
            Self::Hypothesized => "hypothesized",
            Self::Hypothetical => "hypothetical",
            Self::Coverage => "coverage",
            Self::Builtin => "builtin",
        }
    }

    /// Title-case surface spelling used by host/domain JSON and reader output.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Observed => "Observed",
            Self::Inferred => "Inferred",
            Self::Declared => "Declared",
            Self::Unknown => "Unknown",
            Self::Predicted => "Predicted",
            Self::Hypothesized => "Hypothesized",
            Self::Hypothetical => "Hypothetical",
            Self::Coverage => "Coverage",
            Self::Builtin => "Builtin",
        }
    }

    /// Parse a canonical lowercase label or its Title-case surface spelling.
    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|tier| label == tier.label() || label == tier.title())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_labels_and_titles_round_trip() {
        assert_eq!(Tier::ALL.len(), 9);
        for tier in Tier::ALL {
            assert_eq!(Tier::from_label(tier.label()), Some(tier));
            assert_eq!(Tier::from_label(tier.title()), Some(tier));
            assert_ne!(tier.label(), tier.title());
        }
        assert_eq!(Tier::Observed.label(), "observed");
        assert_eq!(Tier::Observed.title(), "Observed");
        assert_eq!(Tier::Builtin.label(), "builtin");
        assert_eq!(Tier::Coverage.title(), "Coverage");
    }

    #[test]
    fn labels_and_titles_are_unique_and_unknown_spellings_refuse() {
        for (index, left) in Tier::ALL.iter().enumerate() {
            for right in &Tier::ALL[index + 1..] {
                assert_ne!(left.label(), right.label());
                assert_ne!(left.title(), right.title());
            }
        }
        assert_eq!(Tier::from_label(""), None);
        assert_eq!(Tier::from_label("OBSERVED"), None);
        assert_eq!(Tier::from_label("candidate"), None);
    }
}
