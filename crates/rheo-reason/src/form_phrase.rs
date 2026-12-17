//! Shared deterministic phrase templates for document findings. Domain model
//! records stay structured; this module verbalizes atoms and rules over the
//! declared predicate kinds without hardcoding domain names.

use std::collections::{BTreeMap, BTreeSet};

pub fn humanize_identifier(text: &str) -> String {
    text.trim()
        .replace('_', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn with_article(kind: &str) -> String {
    let first = kind.chars().next().unwrap_or_default().to_ascii_lowercase();
    if matches!(first, 'a' | 'e' | 'i' | 'o' | 'u') {
        format!("an {kind}")
    } else {
        format!("a {kind}")
    }
}

pub fn sentence(text: impl AsRef<str>) -> String {
    let trimmed = text.as_ref().trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let first_word = trimmed.split_whitespace().next().unwrap_or("");
    let symbol_first = first_word
        .trim_matches(|ch: char| !ch.is_alphanumeric())
        .chars()
        .count()
        <= 1;
    let mut out = if symbol_first {
        trimmed.to_string()
    } else {
        let mut chars = trimmed.chars();
        match chars.next() {
            Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
            None => String::new(),
        }
    };
    if !out.ends_with(['.', '!', '?', ':', ';']) {
        out.push('.');
    }
    out
}

pub fn join_series(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [left, right] => format!("{left} and {right}"),
        many => {
            let (last, rest) = many.split_last().expect("non-empty");
            format!("{}, and {last}", rest.join(", "))
        }
    }
}

fn split_top_level(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (index, ch) in text.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&text[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

fn split_atom(atom: &str) -> Option<(String, Vec<&str>)> {
    let atom = atom.trim().trim_end_matches('.');
    let open = atom.find('(')?;
    let close = atom.rfind(')')?;
    if close <= open || !atom[close + 1..].trim().is_empty() {
        return None;
    }
    let pred = atom[..open].trim().to_ascii_lowercase();
    if pred.is_empty() {
        return None;
    }
    let args: Vec<&str> = split_top_level(&atom[open + 1..close])
        .into_iter()
        .map(str::trim)
        .filter(|arg| !arg.is_empty())
        .collect();
    (!args.is_empty()).then_some((pred, args))
}

fn clean_arg(arg: &str) -> String {
    let arg = arg.trim();
    if let Some(rest) = arg.strip_prefix('?') {
        humanize_identifier(rest)
    } else {
        humanize_identifier(arg)
    }
}

fn variable_names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut seen = BTreeSet::new();
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'?' {
            index += 1;
            continue;
        }
        let start = index + 1;
        let mut end = start;
        while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
            end += 1;
        }
        if end > start {
            let name = humanize_identifier(&text[start..end]);
            if seen.insert(name.clone()) {
                names.push(name);
            }
        }
        index = end.max(index + 1);
    }
    names
}

/// Verbalize one ground or variable atom, using the declared predicate kinds
/// when available. `None` means a formula shape this template does not cover;
/// callers keep the raw attested formula rather than inventing prose.
pub fn verbalize_atom(atom: &str, predicate_kinds: &BTreeMap<String, String>) -> Option<String> {
    let (pred, args) = split_atom(atom)?;
    let kind = predicate_kinds.get(&pred).map(String::as_str).unwrap_or("");
    let human_pred = humanize_identifier(&pred);
    let clean: Vec<String> = args.iter().map(|arg| clean_arg(arg)).collect();
    match clean.as_slice() {
        [arg] => {
            if matches!(
                kind,
                "property" | "law" | "predicate" | "rule" | "attribute"
            ) || pred.ends_with("_law")
                || pred.ends_with("_property")
            {
                Some(format!("the {human_pred} holds for {arg}"))
            } else {
                Some(format!("{arg} is {}", with_article(&human_pred)))
            }
        }
        [left, right] => {
            if let Some(prefix) = pred.strip_suffix("_of") {
                let noun = humanize_identifier(prefix);
                Some(format!("{left} is {} of {right}", with_article(&noun)))
            } else if let Some(rest) = pred.strip_prefix("has_") {
                Some(format!("{left} has {} {right}", humanize_identifier(rest)))
            } else {
                Some(format!("{left} {human_pred} {right}"))
            }
        }
        _ => None,
    }
}

fn unary_variable_modifier(
    clause: &str,
    predicate_kinds: &BTreeMap<String, String>,
) -> Option<(String, String)> {
    let (pred, args) = split_atom(clause)?;
    if args.len() != 1 {
        return None;
    }
    let variable = args[0].trim().strip_prefix('?')?;
    let kind = predicate_kinds.get(&pred).map(String::as_str).unwrap_or("");
    if matches!(
        kind,
        "property" | "law" | "predicate" | "rule" | "attribute"
    ) || pred.ends_with("_law")
        || pred.ends_with("_property")
    {
        return None;
    }
    Some((humanize_identifier(variable), humanize_identifier(&pred)))
}

/// Verbalize a Horn rule `head :- body` over its declared predicate kinds.
/// Unary type conditions on a universal variable hoist into the quantifier:
/// `vector(?x)` + `element_of(?x, carrier)` → "For every vector x, if x is an
/// element of carrier, then the square law holds for x."
pub fn verbalize_rule(rule: &str, predicate_kinds: &BTreeMap<String, String>) -> Option<String> {
    let rule = rule.trim().trim_end_matches('.');
    let (head, body) = rule.split_once(" :- ")?;
    let head_phrase = verbalize_atom(head, predicate_kinds)?;
    let raw_clauses = split_top_level(body);
    let mut remaining = Vec::new();
    let mut modifiers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for clause in &raw_clauses {
        let phrase = verbalize_atom(clause, predicate_kinds)?;
        if let Some((variable, noun)) = unary_variable_modifier(clause, predicate_kinds) {
            modifiers.entry(variable).or_default().push(noun);
        } else {
            remaining.push(phrase);
        }
    }
    if remaining.len() + modifiers.values().map(Vec::len).sum::<usize>() != raw_clauses.len() {
        return None;
    }
    let variables = variable_names(rule);
    let quantified: Vec<String> = variables
        .iter()
        .map(|variable| match modifiers.get(variable) {
            Some(nouns) if !nouns.is_empty() => format!("{} {variable}", nouns.join(" ")),
            _ => variable.clone(),
        })
        .collect();
    let body_phrase = join_series(&remaining);
    let sentence_text = if variables.is_empty() {
        if body_phrase.is_empty() {
            head_phrase.clone()
        } else {
            format!("If {body_phrase}, then {head_phrase}.")
        }
    } else if body_phrase.is_empty() {
        format!("For every {}, {head_phrase}.", join_series(&quantified))
    } else {
        format!(
            "For every {}, if {body_phrase}, then {head_phrase}.",
            join_series(&quantified)
        )
    };
    Some(sentence(sentence_text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds() -> BTreeMap<String, String> {
        BTreeMap::from([
            ("vector".to_string(), "type".to_string()),
            ("element_of".to_string(), "relation".to_string()),
            ("square_law".to_string(), "property".to_string()),
            ("has_component".to_string(), "relation".to_string()),
        ])
    }

    #[test]
    fn atoms_and_rules_verbalize_generically_from_predicate_kinds() {
        let kinds = kinds();
        assert_eq!(
            verbalize_atom("vector(v)", &kinds).as_deref(),
            Some("v is a vector")
        );
        assert_eq!(
            verbalize_atom("element_of(v, carrier)", &kinds).as_deref(),
            Some("v is an element of carrier")
        );
        assert_eq!(
            verbalize_atom("vector(?x)", &kinds).as_deref(),
            Some("x is a vector")
        );
        assert_eq!(
            verbalize_atom("square_law(?x)", &kinds).as_deref(),
            Some("the square law holds for x")
        );
        assert_eq!(
            verbalize_rule(
                "square_law(?x) :- vector(?x), element_of(?x, carrier)",
                &kinds
            )
            .as_deref(),
            Some(
                "For every vector x, if x is an element of carrier, then the square law holds for x."
            )
        );
        assert_eq!(verbalize_atom("raw_thing(a, b, c)", &kinds), None);
    }

    #[test]
    fn sentence_and_series_polish_punctuation() {
        assert_eq!(
            sentence("carrier is a vector space"),
            "Carrier is a vector space."
        );
        assert_eq!(sentence("v is a vector"), "v is a vector.");
        assert_eq!(join_series(&["a".to_string()]), "a");
        assert_eq!(join_series(&["a".to_string(), "b".to_string()]), "a and b");
        assert_eq!(
            join_series(&["a".to_string(), "b".to_string(), "c".to_string()]),
            "a, b, and c"
        );
    }
}
