//! Canonical finding record shared across model, prose, code, and document
//! projections. Builders stay with their host stores; identity is one law.

use crate::canonical::{canonical_json, short_digest};
use plugin_api::Span;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub form: String,
    pub key: String,
    pub kind: String,
    pub status: String,
    pub tier: String,
    pub support: usize,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub spans: Vec<Span>,
    #[serde(default)]
    pub conflict_receipts: Vec<String>,
}

impl Finding {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        form: &str,
        key: &str,
        kind: &str,
        status: &str,
        tier: &str,
        support: usize,
        sources: Vec<String>,
        domains: Vec<String>,
        aliases: Vec<String>,
        spans: Vec<Span>,
        conflict_receipts: Vec<String>,
    ) -> Self {
        let id = format!(
            "finding_{}",
            short_digest(&canonical_json(&json!({
                "form": form,
                "key": key,
            })))
        );
        Self {
            id,
            form: form.to_string(),
            key: key.to_string(),
            kind: kind.to_string(),
            status: status.to_string(),
            tier: tier.to_string(),
            support,
            sources,
            domains,
            aliases,
            spans,
            conflict_receipts,
        }
    }

    pub fn phrases(&self) -> Vec<String> {
        let mut phrases = Vec::new();
        phrases.push(self.key.replace('_', " "));
        for alias in &self.aliases {
            phrases.push(alias.replace('_', " "));
        }
        phrases
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finding_id_is_stable_over_form_and_key() {
        let first = Finding::new(
            "term", "clifford_algebra", "definition", "admitted", "Declared", 1,
            Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(),
        );
        let second = Finding::new(
            "term", "clifford_algebra", "definition", "admitted", "Declared", 9,
            Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(),
        );
        assert_eq!(first.id, second.id);
        assert!(first.id.starts_with("finding_"));
    }
}
