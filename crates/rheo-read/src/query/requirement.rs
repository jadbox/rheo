//! One answer fold: a requirement over admitted claims and events.
//!
//! A question is a requirement — who/what (`subject`), which predicate, when
//! (`interval`), and whether the fact is asserted or denied (`polarity`). The
//! fold projects the ledger onto it. Only admitted rows are returned; a
//! passage is evidence, not a member of the fold.

use crate::graph::GraphReport;
use crate::query::reply::Row;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Requirement {
    pub subject: String,
    pub predicate: String,
    /// The page interval the question is scoped to, when it is scoped.
    pub interval: Option<(u32, u32)>,
    /// `Some(true)` for an asserted fact, `Some(false)` for a denial.
    pub polarity: Option<bool>,
    /// The claim pattern the projection admits (`definition`, …).
    pub pattern: Option<String>,
}

impl Requirement {
    pub fn new(subject: impl Into<String>, predicate: impl Into<String>) -> Self {
        Self {
            subject: subject.into(),
            predicate: predicate.into(),
            interval: None,
            polarity: None,
            pattern: None,
        }
    }
}

/// The closed inflection set used to compare a predicate with a row's verb.
pub(crate) fn predicate_forms(predicate: &str) -> Vec<String> {
    let mut forms = vec![predicate.to_string()];
    for suffix in ["s", "es", "ed", "d", "ing"] {
        forms.push(format!("{predicate}{suffix}"));
    }
    forms.sort();
    forms.dedup();
    forms
}

fn words(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|ch| if ch.is_alphanumeric() { ch } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// A subject matches when its words are a contiguous run.
fn subject_matches(text: &str, subject: &str) -> bool {
    let text = words(text);
    let subject = words(subject);
    !subject.is_empty() && format!(" {text} ").contains(&format!(" {subject} "))
}

fn predicate_matches(verb: &str, predicate: &str) -> bool {
    if predicate.is_empty() {
        return true;
    }
    let verb = words(verb);
    let predicate = words(predicate);
    verb == predicate
        || verb
            .split_whitespace()
            .any(|word| predicate_forms(&predicate).iter().any(|form| *form == word))
}

fn pattern_matches(claim: &crate::graph::ClaimRow, requirement: &Requirement) -> bool {
    requirement
        .pattern
        .as_ref()
        .is_none_or(|pattern| claim.pattern == *pattern)
}

/// The admitted claims for a requirement's pattern and interval, before the
/// subject projection. A definition projection applies its stricter head and
/// reverse filters to these.
pub fn fold_claims<'a>(
    graph: &'a GraphReport,
    requirement: &Requirement,
) -> Vec<&'a crate::graph::ClaimRow> {
    let in_scope = |page: usize| {
        requirement
            .interval
            .is_none_or(|(start, end)| page >= start as usize && page <= end as usize)
    };
    graph
        .claims
        .iter()
        .filter(|claim| in_scope(claim.page) && pattern_matches(claim, requirement))
        .collect()
}

/// Fold the ledger onto a requirement. Claims and events are the admitted
/// rows; the order is page order, so the first row is the earliest support.
pub fn fold(graph: &GraphReport, requirement: &Requirement) -> Vec<Row> {
    let in_scope = |page: usize| {
        requirement
            .interval
            .is_none_or(|(start, end)| page >= start as usize && page <= end as usize)
    };
    let mut rows = Vec::new();
    for claim in &graph.claims {
        if !in_scope(claim.page)
            || !pattern_matches(claim, requirement)
            || !subject_matches(&claim.subject, &requirement.subject)
            || !predicate_matches(&claim.verb, &requirement.predicate)
        {
            continue;
        }
        rows.push(Row {
            label: claim.subject.clone(),
            page: claim.page,
            sentence: claim.sentence.clone(),
            proof: Some(claim.id.clone()),
        });
    }
    for event in &graph.events {
        if !in_scope(event.page) || !predicate_matches(&event.kind, &requirement.predicate) {
            continue;
        }
        // The subject binds through a role, or through the admitted event's
        // own sentence when the parser recorded no agent (`rheo` in backticks
        // is the subject, but only `patient: pdf` was recorded). The row is
        // still an admitted event, so a retraction removes it.
        let role_hit = event
            .roles
            .values()
            .any(|role| subject_matches(role, &requirement.subject));
        if !role_hit && !subject_matches(&event.sentence, &requirement.subject) {
            continue;
        }
        rows.push(Row {
            label: requirement.subject.clone(),
            page: event.page,
            sentence: event.sentence.clone(),
            proof: Some(event.id.clone()),
        });
    }
    rows.sort_by_key(|row| row.page);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_requirement_matches_subject_words_and_predicate_inflections() {
        assert!(subject_matches("`rheo` reads", "rheo"));
        assert!(subject_matches("the consumer rule", "consumer rule"));
        assert!(!subject_matches("the consumer rule", "consumers"));
        assert!(predicate_matches("reads", "read"));
        assert!(predicate_matches("summarize", "summarize"));
        assert!(!predicate_matches("writes", "read"));
    }
}
