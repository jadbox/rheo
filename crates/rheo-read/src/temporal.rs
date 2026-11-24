//! Declared temporal profile: an event's state effects and preconditions.
//!
//! This is data, not a per-verb branch. A document may supply its own table;
//! the default is a small profile for common events. A temporal conflict is an
//! event whose required state was ended earlier with no restart.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporalRole {
    /// The event affects its subject (`Mary died`).
    Subject,
    /// The event affects its object/patient (`John killed Mary`).
    Patient,
}

#[derive(Debug, Clone, Copy)]
pub struct TemporalRule {
    pub event: &'static str,
    pub role: TemporalRole,
    /// States that become true at the event.
    pub starts: &'static [&'static str],
    /// States that become false at the event.
    pub ends: &'static [&'static str],
    /// States that must be true at the event; a prior `ends` with no `starts`
    /// between it and this event is a conflict.
    pub requires: &'static [&'static str],
}

/// The default profile. Add a row to support a new event; do not add an `if`.
pub const DEFAULT_RULES: &[TemporalRule] = &[
    TemporalRule {
        event: "die",
        role: TemporalRole::Subject,
        starts: &[],
        ends: &["alive"],
        requires: &[],
    },
    TemporalRule {
        event: "kill",
        role: TemporalRole::Patient,
        starts: &[],
        ends: &["alive"],
        requires: &[],
    },
    TemporalRule {
        event: "born",
        role: TemporalRole::Subject,
        starts: &["alive", "single"],
        ends: &[],
        requires: &[],
    },
    TemporalRule {
        event: "marry",
        role: TemporalRole::Subject,
        starts: &["married"],
        ends: &["single"],
        requires: &["alive", "single"],
    },
    TemporalRule {
        event: "divorce",
        role: TemporalRole::Subject,
        starts: &["single"],
        ends: &["married"],
        requires: &[],
    },
    TemporalRule {
        event: "graduate",
        role: TemporalRole::Subject,
        starts: &[],
        ends: &[],
        requires: &["alive"],
    },
];

pub fn rule(event: &str) -> Option<&'static TemporalRule> {
    DEFAULT_RULES.iter().find(|rule| rule.event == event)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_is_data_not_a_verb_branch() {
        assert!(rule("die").is_some());
        assert!(rule("marry").is_some());
        assert!(rule("start").is_none(), "an undeclared event has no rule");
        assert_eq!(rule("die").unwrap().ends, &["alive"]);
        assert_eq!(rule("marry").unwrap().requires, &["alive", "single"]);
    }
}
