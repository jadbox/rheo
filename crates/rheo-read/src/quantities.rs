//! Named quantities in prose: `the retry budget is three`.
//!
//! The numeric reader in `plugin-lp` counts dimensioned quantities (parts and
//! bounds). This module extracts the *name* of a stated value, which is what a
//! cross-domain join needs. The grammar is deliberately tiny and exact:
//!
//! ```text
//! [the|a|an] <term> is|are|equals|= <number>
//! ```
//!
//! A hedged or bounded value (`about three`, `at least three`, `3 to 5`) is not
//! a value and is refused. The term is normalized to lowercase words; the value
//! is canonical decimal text, the same shape the code-side constant extractor
//! produces.

use crate::reader;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantityClaim {
    /// Normalized term: lowercase, articles stripped, single spaces.
    pub term: String,
    /// Canonical value: decimal integer or canonical float.
    pub value: String,
    pub page: usize,
    pub sentence: String,
}

/// Extract named quantities from a document. Every row carries its page and
/// sentence; an unparsable or hedged statement produces nothing.
pub fn quantity_claims(text: &str) -> Vec<QuantityClaim> {
    reader::pages(text)
        .into_iter()
        .flat_map(|page| {
            let number = page.number;
            reader::sentences(&page.text)
                .into_iter()
                .filter_map(move |sentence| parse_quantity(&sentence, number))
        })
        .collect()
}

fn parse_quantity(sentence: &str, page: usize) -> Option<QuantityClaim> {
    let lower = sentence.to_ascii_lowercase();
    if has_hedge_or_bound(&lower) || lower.contains(" not ") {
        return None;
    }
    let tokens = reader::tokenize(sentence);
    let copula = tokens
        .iter()
        .position(|token| matches!(token.as_str(), "is" | "are" | "equals" | "="))?;
    if copula == 0 || copula + 1 >= tokens.len() {
        return None;
    }
    let subject: Vec<&str> = tokens[..copula]
        .iter()
        .map(String::as_str)
        .skip_while(|token| matches!(*token, "the" | "a" | "an"))
        .collect();
    if subject.is_empty() || subject.len() > 5 {
        return None;
    }
    if subject.iter().any(|token| {
        matches!(
            *token,
            "it" | "this"
                | "that"
                | "there"
                | "they"
                | "these"
                | "those"
                | "we"
                | "you"
                | "i"
                | "he"
                | "she"
        )
    }) {
        return None;
    }
    let value = canonical_number(&tokens[copula + 1])?;
    // A second number after `to` or a hyphen is a range, not a value.
    if tokens
        .get(copula + 2)
        .is_some_and(|token| matches!(token.as_str(), "to" | "-" | "–"))
        && tokens
            .get(copula + 3)
            .is_some_and(|token| canonical_number(token).is_some())
    {
        return None;
    }
    Some(QuantityClaim {
        term: subject.join(" "),
        value,
        page,
        sentence: sentence.to_string(),
    })
}

fn has_hedge_or_bound(lower: &str) -> bool {
    [
        "about",
        "approximately",
        "roughly",
        "around",
        "nearly",
        "almost",
        "at least",
        "at most",
        "more than",
        "less than",
        "fewer than",
        "no more than",
        "no less than",
        "minimum",
        "maximum",
        "between",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
}

const WORDS: &[(&str, i64)] = &[
    ("zero", 0),
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
    ("thirteen", 13),
    ("fourteen", 14),
    ("fifteen", 15),
    ("sixteen", 16),
    ("seventeen", 17),
    ("eighteen", 18),
    ("nineteen", 19),
    ("twenty", 20),
    ("thirty", 30),
    ("forty", 40),
    ("fifty", 50),
    ("sixty", 60),
    ("seventy", 70),
    ("eighty", 80),
    ("ninety", 90),
];

fn canonical_number(token: &str) -> Option<String> {
    let token = token.replace(',', "");
    let token = token.trim_end_matches('.');
    if token.is_empty() {
        return None;
    }
    if let Ok(value) = token.parse::<i64>() {
        return Some(value.to_string());
    }
    if token.contains('.')
        && let Ok(value) = token.parse::<f64>()
    {
        return Some(value.to_string());
    }
    WORDS
        .iter()
        .find(|(word, _)| *word == token)
        .map(|(_, value)| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_values_are_extracted_with_page_and_sentence() {
        let text = "=== page 1 ===\nThe retry budget is three.\nThe request timeout is 30 seconds.\nA port is 8080.\n";
        let claims = quantity_claims(text);
        assert_eq!(claims.len(), 3);
        assert_eq!(claims[0].term, "retry budget");
        assert_eq!(claims[0].value, "3");
        assert_eq!(claims[0].page, 1);
        assert_eq!(claims[1].term, "request timeout");
        assert_eq!(claims[1].value, "30");
        assert_eq!(claims[2].term, "port");
        assert_eq!(claims[2].value, "8080");
    }

    #[test]
    fn hedges_bounds_ranges_and_pronouns_are_refused() {
        let text = "=== page 1 ===\nThe retry budget is about three.\nThe timeout is at least 30.\nThe port is 3 to 5.\nIt is 3.\nThe value is a single character.\n";
        assert!(quantity_claims(text).is_empty());
    }

    #[test]
    fn floats_and_commas_are_canonical() {
        let text = "=== page 1 ===\nThe ratio is 3.5.\nThe limit is 1,000.\n";
        let claims = quantity_claims(text);
        assert_eq!(claims[0].value, "3.5");
        assert_eq!(claims[1].value, "1000");
    }
}
