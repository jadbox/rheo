//! Exclusive alternatives derived from a document's own definition.
//!
//! A declared group (`red`/`green` in `color`) is hand-authored. A document
//! sometimes states the partition itself:
//!
//! > variables can always be in one of two states: null or not-null.
//!
//! That sentence licenses `null` and `not-null` as alternatives: both cannot
//! hold of one subject. The derivation is narrow on purpose — a colon list
//! after `one of N <kind>` — and refuses everything else. It never guesses a
//! partition from commas or from a single negated claim.

use crate::reader;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExclusiveGroup {
    pub values: Vec<String>,
    /// The sentence that licensed the group.
    pub evidence: String,
}

impl ExclusiveGroup {
    /// Whether two values are distinct members of this group.
    pub fn contains(&self, left: &str, right: &str) -> bool {
        let left = key(left);
        let right = key(right);
        left != right
            && self.values.iter().any(|value| value == &left)
            && self.values.iter().any(|value| value == &right)
    }
}

/// Derive exclusive groups from definitional partition sentences.
pub fn discover(text: &str) -> Vec<ExclusiveGroup> {
    let mut groups = Vec::new();
    for page in reader::pages(text) {
        for sentence in reader::sentences(&page.text) {
            if let Some(group) = from_sentence(&sentence) {
                groups.push(group);
            }
        }
    }
    groups
}

fn from_sentence(sentence: &str) -> Option<ExclusiveGroup> {
    let lower = sentence.to_lowercase();
    let marker = lower.find(" one of ")?;
    let colon = lower[marker..].find(':')? + marker;
    let head = &lower[marker..colon];
    // The kind word is what makes the list a partition, not a random colon.
    let partitioned = [
        "state",
        "states",
        "form",
        "forms",
        "kind",
        "kinds",
        "type",
        "types",
        "way",
        "ways",
        "behavior",
        "behaviors",
        "behaviour",
        "behaviours",
        "case",
        "cases",
    ]
    .iter()
    .any(|cue| head.contains(cue));
    if !partitioned {
        return None;
    }
    let tail = sentence[colon + 1..].trim();
    let tail = tail.trim_end_matches(['.', ';', '!', '?']).trim();
    let mut values: Vec<String> = tail
        .split([',', ';'])
        .flat_map(|part| part.split(" or "))
        .flat_map(|part| part.split(" and "))
        .map(key)
        .filter(|value| !value.is_empty())
        .collect();
    values.sort();
    values.dedup();
    // `a binary crate or a library crate` names the alternatives, not the
    // shared head noun. When every value ends with the same word, drop it.
    if values.len() >= 2
        && values
            .iter()
            .all(|value| value.split_whitespace().count() >= 2)
    {
        let heads: std::collections::BTreeSet<&str> = values
            .iter()
            .filter_map(|value| value.split_whitespace().last())
            .collect();
        if heads.len() == 1 {
            values = values
                .iter()
                .map(|value| {
                    value
                        .rsplit_once(' ')
                        .map(|(head, _)| head.to_string())
                        .unwrap_or_else(|| value.clone())
                })
                .collect();
            values.sort();
            values.dedup();
        }
    }
    if !(2..=6).contains(&values.len()) {
        return None;
    }
    Some(ExclusiveGroup {
        values,
        evidence: sentence.to_string(),
    })
}

fn key(value: &str) -> String {
    let value = value.trim().trim_end_matches(['.', ';', ',', '!', '?']);
    let value = value
        .strip_prefix("a ")
        .or_else(|| value.strip_prefix("an "))
        .or_else(|| value.strip_prefix("the "))
        .unwrap_or(value);
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_definition_derives_an_exclusive_group() {
        let text = "=== page 1 ===\nIn languages with null, variables can always be in one of two states: null or not-null.\n";
        let groups = discover(text);
        assert_eq!(groups.len(), 1, "{groups:?}");
        assert!(groups[0].contains("null", "not-null"));
        assert!(!groups[0].contains("null", "zero"));
        assert!(!groups[0].contains("null", "null"));
        assert!(groups[0].evidence.contains("one of two states"));
    }

    #[test]
    fn a_shared_head_noun_is_not_part_of_the_alternatives() {
        let text = "=== page 1 ===\nA crate can come in one of two forms: a binary crate or a library crate.\n";
        let groups = discover(text);
        assert_eq!(groups.len(), 1, "{groups:?}");
        assert!(groups[0].contains("binary", "library"));
        assert!(!groups[0].contains("binary", "binary crate"));
    }

    #[test]
    fn a_colon_without_a_partition_kind_derives_nothing() {
        assert!(discover("=== page 1 ===\nThe door is open.\n").is_empty());
        assert!(discover("=== page 1 ===\nNote: the door is open.\n").is_empty());
    }
}
