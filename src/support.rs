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
    fn a_missing_role_stays_unknown() {
        let rows = roles(&[("patient", "Namri")]);
        assert_eq!(
            Support::roles_voice("Paul died.", &rows, "active").status,
            SupportStatus::Unknown
        );
    }
}
