//! A small, shared support status for rows produced outside the profile reader.
//!
//! The profile reader carries a richer obligation (polarity, attribution,
//! modality, profile-declared markers). Discovery rows do not all carry a
//! relation frame, so they use the same status vocabulary at a lower tier:
//! a role/mention is named, unresolved, or only provenance-checked.

use crate::candidates::normalize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SupportStatus {
    Supported,
    Provenance,
    Unknown,
}

impl SupportStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Supported => "supported",
            Self::Provenance => "provenance",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SupportProfile {
    pub negation: std::collections::BTreeSet<String>,
    pub reported: std::collections::BTreeSet<String>,
    pub modal: std::collections::BTreeSet<String>,
    pub future: std::collections::BTreeSet<String>,
    pub conditional: std::collections::BTreeSet<String>,
    pub pronouns: std::collections::BTreeSet<String>,
    pub clause: std::collections::BTreeSet<String>,
    pub passive: std::collections::BTreeSet<String>,
}

impl SupportProfile {
    pub fn parse(input: &str) -> Self {
        let mut profile = Self::default();
        for line in input.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('\t') else {
                continue;
            };
            let set = value
                .split('|')
                .map(|cue| cue.trim().to_lowercase())
                .filter(|cue| !cue.is_empty())
                .collect::<std::collections::BTreeSet<_>>();
            match key.trim() {
                "negation" => profile.negation = set,
                "reported" => profile.reported = set,
                "modal" => profile.modal = set,
                "future" => profile.future = set,
                "conditional" => profile.conditional = set,
                "pronoun" => profile.pronouns = set,
                "clause" => profile.clause = set,
                "passive" => profile.passive = set,
                _ => {}
            }
        }
        profile
    }

    pub fn english() -> Self {
        Self::parse(include_str!("../../../corpora/support/english.tsv"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Support {
    pub status: SupportStatus,
    pub detail: String,
}

impl Support {
    pub fn provenance() -> Self {
        Self {
            status: SupportStatus::Provenance,
            detail: "quote only; no role frame".to_string(),
        }
    }

    pub fn mention(sentence: &str, label: &str) -> Self {
        if label.trim().is_empty() {
            return Self::provenance();
        }
        if mentions(sentence, label) {
            Self {
                status: SupportStatus::Supported,
                detail: String::new(),
            }
        } else {
            Self {
                status: SupportStatus::Unknown,
                detail: format!("`{label}` is not named in the sentence"),
            }
        }
    }

    pub fn roles(sentence: &str, roles: &[(String, String)]) -> Self {
        if roles.is_empty() {
            return Self::provenance();
        }
        let missing: Vec<&str> = roles
            .iter()
            .filter(|(_, label)| !label.trim().is_empty() && !mentions(sentence, label))
            .map(|(role, _)| role.as_str())
            .collect();
        if missing.is_empty() {
            Self {
                status: SupportStatus::Supported,
                detail: String::new(),
            }
        } else {
            Self {
                status: SupportStatus::Unknown,
                detail: format!("roles not named: {}", missing.join(", ")),
            }
        }
    }

    /// Role direction when the reader graph has a voice. Passive: patient
    /// before agent. Active: agent before patient. Other roles use the mention
    /// check; a row with no agent/patient pair stays at the mention tier.
    pub fn roles_voice(sentence: &str, roles: &[(String, String)], voice: &str) -> Self {
        let base = Self::roles(sentence, roles);
        if base.status != SupportStatus::Supported {
            return base;
        }
        let position = |role: &str| {
            roles
                .iter()
                .find(|(name, _)| name == role)
                .and_then(|(_, label)| position(sentence, label))
        };
        let (agent, patient) = (position("agent"), position("patient"));
        if let (Some(agent), Some(patient)) = (agent, patient) {
            let ordered = match voice {
                "passive" => patient < agent,
                "active" => agent < patient,
                _ => true,
            };
            if !ordered {
                return Self {
                    status: SupportStatus::Unknown,
                    detail: format!("{voice} role order is reversed"),
                };
            }
        }
        base
    }
    pub fn check(
        sentence: &str,
        roles: &[(String, String)],
        voice: &str,
        profile: &SupportProfile,
    ) -> Self {
        let base = Self::roles_voice(sentence, roles, voice);
        if base.status != SupportStatus::Supported {
            return base;
        }
        if let Some((kind, marker)) = marker(&main_clause(sentence), profile) {
            if strong_definitional(sentence) || (kind == "negation" && definitional(sentence)) {
                return base;
            }
            return Self {
                status: SupportStatus::Unknown,
                detail: format!("{kind} marker `{marker}`"),
            };
        }
        base
    }

    pub fn check_mention(sentence: &str, label: &str, profile: &SupportProfile) -> Self {
        let base = Self::mention(sentence, label);
        if base.status != SupportStatus::Supported {
            return base;
        }
        if let Some((kind, marker)) = marker(&main_clause(sentence), profile) {
            if strong_definitional(sentence) || (kind == "negation" && definitional(sentence)) {
                return base;
            }
            return Self {
                status: SupportStatus::Unknown,
                detail: format!("{kind} marker `{marker}`"),
            };
        }
        base
    }

    pub fn check_text(sentence: &str, profile: &SupportProfile) -> Self {
        if let Some((kind, marker)) = marker(&main_clause(sentence), profile) {
            if strong_definitional(sentence) || (kind == "negation" && definitional(sentence)) {
                return Self::provenance();
            }
            return Self {
                status: SupportStatus::Unknown,
                detail: format!("{kind} marker `{marker}`"),
            };
        }
        Self::provenance()
    }
}

/// A definition can define a negative term (`Unknown means no attested answer`).
/// The negation belongs to the definiendum, not to a claim about the subject.
fn strong_definitional(sentence: &str) -> bool {
    let lower = sentence.to_lowercase();
    [" means ", " refers to ", " is defined as "]
        .iter()
        .any(|cue| lower.contains(cue))
}

fn definitional(sentence: &str) -> bool {
    let lower = sentence.to_lowercase();
    [" means ", " refers to ", " is defined as ", " is called "]
        .iter()
        .any(|cue| lower.contains(cue))
        || (lower.contains(" is ") && (lower.contains(", not ") || lower.contains(": ")))
}

/// The main clause: the text before a clause boundary (`: ` or `; `). A hedge
/// in a subordinate clause does not change the main claim; a hedge or negation
/// before the boundary still disqualifies.
fn main_clause(sentence: &str) -> String {
    // A line break is whitespace: a cue split across lines still matches.
    let text: String = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut end = text.len();
    // `X is Y, not Z`: the contrast is an appendage, not the main clause.
    for cue in [": ", "; ", ", not "] {
        if let Some(at) = text.find(cue) {
            end = end.min(at);
        }
    }
    // A coordinated clause carries its own polarity: `X is A and executes no
    // B` asserts A. Take the leading clause when both sides can stand alone.
    let mut split: Option<usize> = None;
    for cue in [", and ", " and ", ", but ", " but "] {
        if let Some(at) = text[..end].find(cue) {
            let left = text[..at].trim();
            let right = text[at + cue.len()..].trim();
            if left.split_whitespace().count() >= 3 && right.split_whitespace().count() >= 3 {
                split = Some(split.map_or(at, |current| current.min(at)));
            }
        }
    }
    if let Some(at) = split {
        end = at;
    }
    text[..end].to_string()
}

fn marker(sentence: &str, profile: &SupportProfile) -> Option<(&'static str, String)> {
    let sets: [(&'static str, &std::collections::BTreeSet<String>); 5] = [
        ("negation", &profile.negation),
        ("reported", &profile.reported),
        ("modal", &profile.modal),
        ("future", &profile.future),
        ("conditional", &profile.conditional),
    ];
    for (kind, markers) in sets {
        for marker in markers {
            if mentions(sentence, marker) {
                return Some((kind, marker.clone()));
            }
        }
    }
    None
}

fn position(sentence: &str, label: &str) -> Option<usize> {
    let haystack = normalize(sentence);
    let tokens: Vec<&str> = haystack.split_whitespace().collect();
    let needle = normalize(label);
    let parts: Vec<&str> = needle.split_whitespace().collect();
    if parts.is_empty() {
        return None;
    }
    for at in 0..=tokens.len().saturating_sub(parts.len()) {
        if tokens.get(at..at + parts.len()) == Some(parts.as_slice()) {
            return Some(at);
        }
    }
    None
}

fn mentions(sentence: &str, label: &str) -> bool {
    let haystack = normalize(sentence);
    let needle = normalize(label);
    if needle.is_empty() {
        return false;
    }
    let mut start = 0usize;
    while let Some(at) = haystack[start..].find(&needle) {
        let at = start + at;
        let end = at + needle.len();
        let left = haystack[..at].chars().next_back();
        let right = haystack[end..].chars().next();
        if left.is_none_or(|ch| !ch.is_alphanumeric())
            && right.is_none_or(|ch| !ch.is_alphanumeric())
        {
            return true;
        }
        start = at + needle.len();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roles(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(role, label)| (role.to_string(), label.to_string()))
            .collect()
    }

    #[test]
    fn voice_checks_patient_agent_order() {
        let passive = roles(&[("patient", "Namri"), ("agent", "Paul")]);
        assert_eq!(
            Support::roles_voice("Namri was killed by Paul.", &passive, "passive").status,
            SupportStatus::Supported
        );
        assert_eq!(
            Support::roles_voice("Paul was killed by Namri.", &passive, "passive").status,
            SupportStatus::Unknown
        );
        let active = roles(&[("agent", "Paul"), ("patient", "Namri")]);
        assert_eq!(
            Support::roles_voice("Paul killed Namri.", &active, "active").status,
            SupportStatus::Supported
        );
        assert_eq!(
            Support::roles_voice("Namri killed Paul.", &active, "active").status,
            SupportStatus::Unknown
        );
    }

    #[test]
    fn a_definition_of_a_negative_term_is_supported() {
        let profile = SupportProfile::english();
        assert_eq!(
            Support::check_mention(
                "Unknown means no attested answer was found.",
                "unknown",
                &profile
            )
            .status,
            SupportStatus::Supported
        );
        assert_eq!(
            Support::check_mention("Alia is not possessed.", "Alia", &profile).status,
            SupportStatus::Unknown
        );
        assert_eq!(
            Support::check_mention(
                "The certificate is provenance, not proof of optimality.",
                "certificate",
                &profile
            )
            .status,
            SupportStatus::Supported
        );
        assert_eq!(
            Support::check_mention(
                "The oracle is offline: no daemon and no state.",
                "oracle",
                &profile
            )
            .status,
            SupportStatus::Supported
        );
        assert_eq!(
            Support::check_mention(
                "refused means the question is outside the fragment and says why.",
                "refused",
                &profile
            )
            .status,
            SupportStatus::Supported
        );
    }

    #[test]
    fn a_missing_role_stays_unknown() {
        let rows = roles(&[("patient", "Namri")]);
        assert_eq!(
            Support::roles_voice("Paul died.", &rows, "active").status,
            SupportStatus::Unknown
        );
    }

    #[test]
    fn a_second_coordinated_clause_does_not_negate_the_first() {
        let profile = SupportProfile::english();
        assert_eq!(
            Support::check_mention(
                "The engine is CPU-only and executes no process.",
                "engine",
                &profile
            )
            .status,
            SupportStatus::Supported
        );
        // A negation in the leading clause still disqualifies.
        assert_eq!(
            Support::check_mention(
                "The engine is not exact and runs quickly.",
                "engine",
                &profile
            )
            .status,
            SupportStatus::Unknown
        );
    }

    #[test]
    fn a_definitional_contrast_does_not_negate_the_claim() {
        assert_eq!(
            Support::check_mention(
                // The cue is split across a line, so the clause fold must
                // normalize whitespace before it looks for `, not `.
                "Unification is syntactic. PGA meet/join is for constraints,\n   not for rule matching.",
                "unification",
                &SupportProfile::english()
            )
            .status,
            SupportStatus::Supported
        );
    }

    #[test]
    fn support_status_labels_and_check() {
        assert_eq!(SupportStatus::Supported.label(), "supported");
        assert_eq!(SupportStatus::Provenance.label(), "provenance");
        assert_eq!(SupportStatus::Unknown.label(), "unknown");
        let support = Support::check(
            "Alice opened the door.",
            &[("agent".to_string(), "alice".to_string())],
            "active",
            &SupportProfile::english(),
        );
        assert_eq!(support.status, SupportStatus::Supported);
    }
}
