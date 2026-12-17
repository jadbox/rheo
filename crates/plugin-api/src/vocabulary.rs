//! Shared finding/span/refusal vocabulary.
//!
//! Producers keep their own domain records, but the provenance span and a
//! named refusal have one shape so new producers do not invent parallel forms.

use serde::{Deserialize, Serialize};

/// A provenance span: one source, one locator inside it, optional content
/// digest/domain identity. Prose page quotes, code lines, and domain claims
/// all project to this record.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Span {
    pub source: String,
    #[serde(default)]
    pub source_hash: String,
    pub locator: String,
    #[serde(default)]
    pub domain_id: String,
}

impl Span {
    pub fn new(source: impl Into<String>, locator: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            source_hash: String::new(),
            locator: locator.into(),
            domain_id: String::new(),
        }
    }
}

/// A named refusal: a stable code plus the human detail/remedy. The surface
/// chooses its rendering; the code is never invented at the call site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: String,
    pub detail: String,
}

impl Refusal {
    pub fn new(code: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            detail: detail.into(),
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for Refusal {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_span_and_one_refusal_shape_round_trip() {
        let span = Span::new("book.md", "p4:12");
        let json = serde_json::to_value(&span).expect("serialize");
        assert_eq!(json["source"], "book.md");
        assert_eq!(json["locator"], "p4:12");
        let back: Span = serde_json::from_value(json).expect("deserialize");
        assert_eq!(back, span);
        let refusal = Refusal::new("binary", "file contains NUL");
        assert_eq!(refusal.code, "binary");
        assert_eq!(refusal.to_string(), "binary: file contains NUL");
    }
}
