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
    /// Returns `true` when `left != right && self.values.iter().any(|value| value == &left) && self.values.iter().any(|value| value == &right)`.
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
    // PDF line wraps are layout, not sentence structure.
    let flat = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = flat.to_lowercase();
    let (start, end) = list_region(&lower)?;
    let tail = flat[end..].trim();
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
    // `recoverable and unrecoverable errors` names the head once; move it.
    if values.len() >= 2 {
        let multi: Vec<usize> = values
            .iter()
            .enumerate()
            .filter(|(_, value)| value.split_whitespace().count() > 1)
            .map(|(index, _)| index)
            .collect();
        if multi.len() == 1
            && let Some((head, _)) = values[multi[0]].rsplit_once(' ')
        {
            values[multi[0]] = head.to_string();
            values.sort();
            values.dedup();
        }
    }
    if !(2..=8).contains(&values.len()) {
        return None;
    }
    let _ = start;
    let evidence = sentence.to_string();
    Some(ExclusiveGroup { values, evidence })
}

/// The colon (or partition verb) that introduces a list, and the byte offset
/// just after it. A number word (`two`..`six`) must precede a kind noun before
/// the colon; a colon after an unrelated clause refuses.
fn list_region(lower: &str) -> Option<(usize, usize)> {
    for verb in [
        " divided into ",
        " split into ",
        " classified as ",
        " falls into ",
        " fall into ",
    ] {
        if let Some(index) = lower.find(verb)
            && looks_like_list(&lower[index + verb.len()..])
        {
            return Some((index, index + verb.len()));
        }
    }
    let colon = lower.find(':')?;
    let head = &lower[..colon];
    let kinds = [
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
        "category",
        "categories",
        "class",
        "classes",
        "group",
        "groups",
        "representation",
        "representations",
        "variant",
        "variants",
    ];
    let (kind_at, kind) = kinds
        .iter()
        .filter_map(|cue| head.rfind(cue).map(|at| (at, *cue)))
        .max_by_key(|(at, _)| *at)?;
    let kind_end = kind_at + kind.len();
    // The colon must follow the kind phrase closely, with no clause break.
    let gap = &head[kind_end..];
    if gap.chars().count() > 45 || gap.contains(['\n', '.', ';', '{', '}']) {
        return None;
    }
    let before_kind = &head[..kind_at];
    let number_at = ["one", "two", "three", "four", "five", "six"]
        .iter()
        .filter_map(|word| before_kind.rfind(word))
        .max()?;
    // The number and the kind must be one phrase.
    if before_kind[number_at..].chars().count() > 20
        || before_kind[number_at..].contains(['\n', '.', ','])
    {
        return None;
    }
    if !looks_like_list(&lower[colon + 1..]) {
        return None;
    }
    Some((number_at, colon + 1))
}

/// A short prose list. Code, a clause break, or long values are refused; the
/// derivation is deliberately narrower than "any colon after a number".
fn looks_like_list(tail: &str) -> bool {
    let tail = tail.trim();
    if tail.is_empty() || tail.chars().count() > 120 {
        return false;
    }
    if tail.contains([
        '\n', '{', '}', '(', ')', '=', '/', '_', '[', ']', '<', '>', ';', ':',
    ]) {
        return false;
    }
    let mut values = 0usize;
    for part in tail
        .split([',', ';'])
        .flat_map(|part| part.split(" and "))
        .flat_map(|part| part.split(" or "))
    {
        let part = part.trim().trim_end_matches('.');
        if part.is_empty() {
            continue;
        }
        if part.chars().count() > 40 || part.contains(" is ") || part.contains(" are ") {
            return false;
        }
        if part.split_whitespace().count() > 4 {
            return false;
        }
        values += 1;
    }
    (2..=6).contains(&values)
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
