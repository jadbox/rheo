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
